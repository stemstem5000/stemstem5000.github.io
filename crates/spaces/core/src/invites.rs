//! Inviting someone to a space by their username.
//!
//! Every account has a key pair in `keys/<username>.json` (see
//! [`crate::keypair`]). An invitation is a file in `invites/<username>/`,
//! encrypted for that person's public key: it holds the space's key, so only
//! they get in. After opening it they have the key in their account.
//!
//! Outside, the file shows only for whom it is. Inside a first layer (a key
//! pair made just for this file with the recipient's) is the sender's public
//! key, and in a second layer the content, encrypted with the key both people
//! share. So nobody can write an invitation in the name of someone whose
//! public key the recipient knows.
//!
//! Anyone with a token can write any file, also someone else's `keys/` file.
//! The account therefore remembers the keys of people it dealt with
//! ([`KnownPerson`]), and two people can compare a code ([`safety_code`]).
//!
//! When a space gets a new key, those who stay get it the same way
//! (`renewal`): their devices take it over without asking, if it comes from
//! someone they know to be in the space.

use futures_util::future::join_all;
use serde::{Deserialize, Serialize};

use crate::Error;
use crate::account::Keyring;
use crate::crypto::{Crypto, DEFAULT_ITERATIONS, KdfParams, PublicJwk, decrypt_text, encrypt_text};
use crate::encoding::{base64_to_bytes, bytes_to_base64};
use crate::keypair::{KeyPair, KeyPlace, open_pair, public_key, shared_key};
use crate::store::{DataStore, EntryType};
use crate::validation::is_hex_id;

pub const KEYS_DIR: &str = "keys";
pub const INVITES_DIR: &str = "invites";
const KEY_FORMAT: &str = "spaces-person-key";
const FORMAT: &str = "spaces-invitation";
const FORMAT_VERSION: u32 = 1;
/// Anyone with a token can put files there: no more than this are read.
const MAX_READ: usize = 40;

/// Someone this account dealt with, by the key they had then.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct KnownPerson {
    pub name: String,
    pub key: PublicJwk,
    /// ISO 8601
    pub updated_at: String,
}

/// Whether a person's public key is the one this account knows.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Trust {
    Known,
    /// The first time this account deals with them.
    New,
    /// This name had another key before.
    Changed,
}

impl Keyring {
    pub fn trust(&self, name: &str, key: &PublicJwk) -> Trust {
        // The name counts first: also the key of someone else this account knows is the wrong one for it.
        match self.people.iter().find(|p| p.name == name) {
            Some(person) if person.key == *key => Trust::Known,
            Some(_) => Trust::Changed,
            // A new username.
            None if self.people.iter().any(|p| p.key == *key) => Trust::Known,
            None => Trust::New,
        }
    }

    /// Remembers the person's key, in place of what was known of the name or the key.
    pub fn remember_person(&mut self, name: &str, key: &PublicJwk, now: &str) {
        if self.people.iter().any(|p| p.name == name && p.key == *key) {
            return;
        }
        self.people.retain(|p| p.name != name && p.key != *key);
        self.people.push(KnownPerson { name: name.to_owned(), key: key.clone(), updated_at: now.to_owned() });
    }
}

/// Both lists in one; of two entries for a name or a key, the newer counts.
pub(crate) fn merge_people(theirs: &[KnownPerson], mine: &[KnownPerson]) -> Vec<KnownPerson> {
    let mut all: Vec<&KnownPerson> = theirs.iter().chain(mine).collect();
    all.sort_by(|a, b| b.updated_at.cmp(&a.updated_at));
    let mut merged: Vec<KnownPerson> = Vec::new();
    for person in all {
        if !merged.iter().any(|p| p.name == person.name || p.key == person.key) {
            merged.push(person.clone());
        }
    }
    merged.sort_by(|a, b| a.name.cmp(&b.name));
    merged
}

fn key_path(username: &str) -> String {
    format!("{KEYS_DIR}/{username}.json")
}

fn invites_dir(username: &str) -> String {
    format!("{INVITES_DIR}/{username}")
}

fn invite_path(username: &str, id: &str) -> String {
    format!("{INVITES_DIR}/{username}/{id}.json")
}

/// The account's own key pair, made the first time; `key` is the account's key.
/// Not bound to the username, which can change.
pub async fn open_person_key<C: Crypto>(
    store: &impl DataStore,
    crypto: &C,
    username: &str,
    key: &C::Key,
) -> Result<KeyPair, Error> {
    let place = KeyPlace {
        path: key_path(username),
        format: KEY_FORMAT,
        owner: "",
        label: format!("Einladungsschlüssel von {username}"),
    };
    open_pair(store, crypto, &place, key).await
}

/// The public key others see for this username; None if there is none yet.
pub async fn person_key(store: &impl DataStore, username: &str) -> Result<Option<PublicJwk>, Error> {
    Ok(store.read(&key_path(username)).await?.and_then(|f| public_key(KEY_FORMAT, &f.text)))
}

/// After a new username: key pair and open invitations move along.
pub async fn move_person(store: &impl DataStore, old: &str, new: &str) -> Result<(), Error> {
    let mut paths = vec![(key_path(old), key_path(new))];
    for entry in store.list(&invites_dir(old)).await?.into_iter().take(MAX_READ) {
        paths.push((format!("{}/{}", invites_dir(old), entry.name), format!("{}/{}", invites_dir(new), entry.name)));
    }
    for (from, to) in paths {
        let Some(file) = store.read(&from).await? else { continue };
        // Whoever had this name before left theirs behind.
        let there = store.read(&to).await?;
        let message = format!("Einladungen von {old} gehören jetzt {new}");
        store.write(&to, &file.text, there.as_ref().map(|f| f.sha.as_str()), &message).await?;
        store.remove(&from, &file.sha, &message).await?;
    }
    Ok(())
}

/// After an account was deleted: its key and the invitations for it.
pub async fn forget_person(store: &impl DataStore, username: &str) -> Result<(), Error> {
    for id in invitation_ids(store, username).await? {
        remove_invitation(store, username, &id).await?;
    }
    let path = key_path(username);
    let Some(file) = store.read(&path).await? else { return Ok(()) };
    store.remove(&path, &file.sha, &format!("Einladungsschlüssel von {username} entfernt")).await
}

/// What an invitation says.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Offer {
    /// The app's folder in the data repository (`budget`, `meals`, …).
    pub app: String,
    pub space_id: String,
    pub space_name: String,
    /// The space's key, 32 bytes base64.
    pub key: String,
    /// The salt in the space's file the key belongs to.
    pub salt: String,
    /// The sender's username, as their device gives it.
    pub from: String,
    /// ISO 8601
    pub sent_at: String,
    /// A new key for a space the person is in already.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub renewal: bool,
}

impl Offer {
    pub fn raw_key(&self) -> Option<Vec<u8>> {
        base64_to_bytes(&self.key).filter(|k| k.len() == 32)
    }
}

/// An invitation that was opened.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Invitation {
    pub id: String,
    /// Proven: only the owner of this key could write the offer.
    pub sender: PublicJwk,
    pub offer: Offer,
}

#[derive(Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct InvitationFile {
    format: String,
    format_version: u32,
    /// The public half of a key pair made only for this file.
    ephemeral: PublicJwk,
    iv: String,
    data: String,
}

/// Inside the first layer: who sends it, and the offer in the second one.
#[derive(Serialize, Deserialize)]
struct Envelope {
    sender: PublicJwk,
    iv: String,
    data: String,
}

fn outer_context(id: &str, ephemeral: &PublicJwk, to: &PublicJwk) -> String {
    format!("{FORMAT}:v{FORMAT_VERSION}:{id}:{}:{}", ephemeral.key_id(), to.key_id())
}

fn inner_context(outer: &str, sender: &PublicJwk) -> String {
    format!("{outer}:from:{}", sender.key_id())
}

/// Encrypts `offer` for the owner of `to`, as the text of its file.
pub async fn seal_offer<C: Crypto>(
    crypto: &C,
    me: &KeyPair,
    to: &PublicJwk,
    id: &str,
    offer: &Offer,
) -> Result<String, Error> {
    let (private, ephemeral) = crypto.generate_agreement_key().await?;
    let outer = outer_context(id, &ephemeral, to);
    let inner = inner_context(&outer, &me.public);
    let offer = serde_json::to_string(offer).expect("offers serialize");
    let sealed = encrypt_text(crypto, &shared_key(crypto, &me.private, to, &inner).await?, &offer, &inner).await?;
    let envelope = Envelope { sender: me.public.clone(), iv: sealed.iv, data: sealed.data };
    let envelope = serde_json::to_string(&envelope).expect("envelopes serialize");
    let sealed = encrypt_text(crypto, &shared_key(crypto, &private, to, &outer).await?, &envelope, &outer).await?;
    let file = InvitationFile {
        format: FORMAT.into(),
        format_version: FORMAT_VERSION,
        ephemeral,
        iv: sealed.iv,
        data: sealed.data,
    };
    Ok(format!("{}\n", serde_json::to_string_pretty(&file).expect("files serialize")))
}

/// None if it is not for this person, damaged or forged.
pub async fn open_invitation<C: Crypto>(crypto: &C, me: &KeyPair, id: &str, text: &str) -> Option<Invitation> {
    let file: InvitationFile = serde_json::from_str(text).ok()?;
    if file.format != FORMAT || file.format_version != FORMAT_VERSION || !file.ephemeral.is_valid() {
        return None;
    }
    let outer = outer_context(id, &file.ephemeral, &me.public);
    let key = shared_key(crypto, &me.private, &file.ephemeral, &outer).await.ok()?;
    let envelope = decrypt_text(crypto, &key, &file.iv, &file.data, &outer).await.ok()?;
    let envelope: Envelope = serde_json::from_str(&envelope).ok()?;
    if !envelope.sender.is_valid() {
        return None;
    }
    let inner = inner_context(&outer, &envelope.sender);
    let key = shared_key(crypto, &me.private, &envelope.sender, &inner).await.ok()?;
    let offer = decrypt_text(crypto, &key, &envelope.iv, &envelope.data, &inner).await.ok()?;
    let offer: Offer = serde_json::from_str(&offer).ok()?;
    (is_hex_id(&offer.space_id) && offer.raw_key().is_some()).then(|| Invitation {
        id: id.to_owned(),
        sender: envelope.sender,
        offer,
    })
}

/// Puts the invitation `id` (16 hex digits) there for `username`, in place of an earlier one with this id.
pub async fn send_invitation<C: Crypto>(
    store: &impl DataStore,
    crypto: &C,
    me: &KeyPair,
    username: &str,
    to: &PublicJwk,
    id: &str,
    offer: &Offer,
) -> Result<(), Error> {
    let path = invite_path(username, id);
    let text = seal_offer(crypto, me, to, id, offer).await?;
    let there = store.read(&path).await?;
    let sha = there.as_ref().map(|f| f.sha.as_str());
    store.write(&path, &text, sha, &format!("Einladung für {username}")).await.map(|_| ())
}

/// The invitations waiting for this person, newest first.
pub async fn list_invitations<C: Crypto>(
    store: &impl DataStore,
    crypto: &C,
    me: &KeyPair,
    username: &str,
) -> Result<Vec<Invitation>, Error> {
    let ids: Vec<String> = invitation_ids(store, username).await?.into_iter().take(MAX_READ).collect();
    let read = join_all(ids.iter().map(async |id| {
        let file = store.read(&invite_path(username, id)).await?;
        Ok::<_, Error>(match file {
            Some(file) => open_invitation(crypto, me, id, &file.text).await,
            None => None,
        })
    }))
    .await;
    let mut found = Vec::new();
    for invitation in read {
        found.extend(invitation?);
    }
    found.sort_by(|a, b| b.offer.sent_at.cmp(&a.offer.sent_at));
    Ok(found)
}

/// The ids of the invitations waiting for `username`: anyone can see that they are there.
pub async fn invitation_ids(store: &impl DataStore, username: &str) -> Result<Vec<String>, Error> {
    let entries = store.list(&invites_dir(username)).await?;
    Ok(entries
        .into_iter()
        .filter(|e| e.kind == EntryType::File)
        .filter_map(|e| e.name.strip_suffix(".json").filter(|id| is_hex_id(id)).map(str::to_owned))
        .collect())
}

/// Takes an invitation away: answered, or withdrawn. Fine if it is gone already.
pub async fn remove_invitation(store: &impl DataStore, username: &str, id: &str) -> Result<(), Error> {
    let path = invite_path(username, id);
    let Some(file) = store.read(&path).await? else { return Ok(()) };
    store.remove(&path, &file.sha, &format!("Einladung für {username} entfernt")).await
}

/// The offer for a space's key as it is now.
#[allow(clippy::too_many_arguments)]
pub fn offer(
    app: &str,
    space_id: &str,
    space_name: &str,
    raw_key: &[u8],
    salt: &str,
    from: &str,
    now: &str,
    renewal: bool,
) -> Offer {
    Offer {
        app: app.to_owned(),
        space_id: space_id.to_owned(),
        space_name: space_name.to_owned(),
        key: bytes_to_base64(raw_key),
        salt: salt.to_owned(),
        from: from.to_owned(),
        sent_at: now.to_owned(),
        renewal,
    }
}

/// One emoji per byte of the code: easy to tell apart, and each a single character.
#[rustfmt::skip]
pub const CODE_EMOJIS: [char; 256] = [
    '🐶', '🐱', '🐭', '🐰', '🦊', '🐻', '🐼', '🐨', '🐯', '🦁', '🐮', '🐷', '🐸', '🐵', '🐔', '🐧',
    '🦅', '🦉', '🦇', '🐺', '🐗', '🐴', '🦄', '🐝', '🐛', '🦋', '🐌', '🐞', '🐜', '🦂', '🐢', '🐍',
    '🦎', '🦖', '🐙', '🦐', '🦀', '🐡', '🐟', '🐬', '🐳', '🦈', '🐊', '🦓', '🦍', '🐘', '🦛', '🦏',
    '🐪', '🦒', '🦘', '🐑', '🦙', '🐐', '🦌', '🦃', '🦚', '🦜', '🦢', '🦩', '🦝', '🦨', '🦦', '🦥',
    '🦔', '🌵', '🎄', '🌲', '🌴', '🍀', '🍁', '🍄', '🐚', '💐', '🌷', '🌹', '🌻', '🌙', '🌍', '🪐',
    '⭐', '🌈', '🔥', '🌊', '⛄', '⚡', '🍏', '🍐', '🍊', '🍋', '🍌', '🍉', '🍇', '🍓', '🫐', '🍒',
    '🍑', '🥭', '🍍', '🥥', '🥝', '🍅', '🍆', '🥑', '🥦', '🌽', '🥕', '🧄', '🧅', '🥔', '🍞', '🥐',
    '🧀', '🥚', '🥓', '🍗', '🍔', '🍟', '🍕', '🌭', '🌮', '🥗', '🍝', '🍣', '🍦', '🎂', '🍭', '🍿',
    '🍩', '🍪', '🥜', '🍯', '🥛', '🍵', '🍺', '🍷', '🧊', '🥄', '⚽', '🏀', '🏈', '🎾', '🎱', '🏓',
    '🥊', '🎿', '🛷', '🏆', '🎨', '🎬', '🎤', '🎧', '🎹', '🥁', '🎷', '🎺', '🎸', '🎻', '🎲', '🎯',
    '🎳', '🎮', '🧩', '🚗', '🚌', '🚑', '🚒', '🚜', '🚲', '🛵', '🚨', '🚂', '🚀', '🛸', '🚁', '⛵',
    '⚓', '⛽', '🚦', '🗽', '🏰', '🎡', '🎢', '⛲', '🌋', '⛺', '🏠', '🏭', '⛪', '⌚', '📱', '💻',
    '📷', '📺', '📻', '⏰', '🔋', '💡', '💎', '🔧', '🔨', '🧲', '💣', '🔪', '🏺', '🔮', '💈', '🔭',
    '🔬', '💊', '💉', '🧹', '🧻', '🚽', '🔑', '🚪', '🪑', '🧸', '🎁', '🎈', '🎀', '📦', '📌', '📎',
    '📏', '🔒', '🔍', '📚', '💌', '👑', '👒', '🎩', '🎓', '👓', '👟', '👢', '👗', '👖', '🧦', '🧤',
    '🧣', '👜', '🎒', '💍', '🤖', '👻', '💀', '👽', '🎃', '👀', '👂', '🦷', '🦴', '🧠', '👍', '✋',
];

/// The code two people see if each has the other's real key: twelve emojis.
/// Each stands for a byte (96 bits in all), and the code is derived slowly,
/// so nobody can try out keys until two of them lead to the same one.
pub async fn safety_code(crypto: &impl Crypto, one: &PublicJwk, other: &PublicJwk) -> Result<Vec<char>, Error> {
    let mut keys = [one.key_id(), other.key_id()];
    keys.sort();
    let kdf = KdfParams {
        name: "PBKDF2".into(),
        hash: "SHA-256".into(),
        iterations: DEFAULT_ITERATIONS,
        salt: bytes_to_base64(b"spaces-safety-code:v1"),
        random: false,
    };
    let bits = crypto.derive_bits(&keys.join(":"), &kdf).await?;
    Ok(bits.iter().take(12).map(|byte| CODE_EMOJIS[usize::from(*byte)]).collect())
}
