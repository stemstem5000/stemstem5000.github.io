//! Inviting by username in the browser (see `spaces_core::invites`): this
//! person's key pair, sending, answering and withdrawing invitations, and
//! giving a space a new key while those who stay keep their access.
//!
//! Keys and invitations are at the root of the data repository. Their commits
//! do not name the person: everyone with a token could read who invites whom.

use spaces_core::lang::tr;
use spaces_core::trf;
use std::cell::RefCell;
use std::rc::Rc;

use futures_util::future::join_all;
use leptos::prelude::*;
use spaces_core::account::{Account, normalize_username};
use spaces_core::crypto::{Crypto, PublicJwk, new_random_key, random_key_params};
use spaces_core::encoding::base64_to_bytes;
use spaces_core::invites::{
    Invitation, Trust, invitation_ids, list_invitations, offer, open_person_key, person_key, remove_invitation,
    safety_code, send_invitation,
};
use spaces_core::keypair::KeyPair;
use spaces_core::offline::open_copy;
use spaces_core::space::{Invited, Member, load_space, rekey_space, space_path};
use spaces_core::{DataStore, Error, Space};
use web_sys::CryptoKey;

use crate::account::{accept_space, add_space, current, remember_person, signed_in_user};
use crate::browser::now_iso;
use crate::config::{SpaceApp, app};
use crate::device::{StoredKey, load_own_access, store_key};
use crate::editor::{Doc, SpaceEditor};
use crate::offline::load_copy;
use crate::store::{Store, open_data_store_of, open_ticket_store};
use crate::web_crypto::WebCrypto;

thread_local! {
    /// This person's key pair, read once per page.
    static MINE: RefCell<Option<(String, KeyPair)>> = const { RefCell::new(None) };
}

fn other(message: impl Into<String>) -> Error {
    Error::Other(message.into())
}

fn store() -> Result<Rc<Store>, Error> {
    Ok(open_ticket_store(app(), &load_own_access().ok_or(Error::Access)?))
}

/// The signed-in account and its key pair, which is made the first time.
async fn mine() -> Result<(Account<CryptoKey>, KeyPair), Error> {
    let account = current().await?.ok_or_else(|| other(tr("Melde dich zuerst an.", "Sign in first.")))?;
    let known = MINE.with(|m| m.borrow().clone()).filter(|(name, _)| *name == account.username);
    if let Some((_, pair)) = known {
        return Ok((account, pair));
    }
    let pair = open_person_key(&*store()?, &WebCrypto, &account.username, &account.key).await?;
    MINE.with(|m| *m.borrow_mut() = Some((account.username.clone(), pair.clone())));
    Ok((account, pair))
}

/// How this account appears in a space's list of members, with its public key if it can be read.
pub async fn own_member() -> Option<Member> {
    let member = current().await.ok()??.member()?;
    let key = mine().await.ok().map(|(_, pair)| pair.public);
    Some(Member { key, ..member })
}

/// The emojis to compare with the owner of `key`.
pub async fn code_with(key: &PublicJwk) -> Result<Vec<char>, Error> {
    let (_, me) = mine().await?;
    safety_code(&WebCrypto, &me.public, key).await
}

// Receiving

/// How sure it is that an invitation comes from who it says.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Sender {
    /// The key this account knows of them.
    Known,
    /// The first time; the key is the one kept for this username.
    New,
    /// Another key than the one known or kept for this username.
    Doubtful,
}

/// An invitation waiting for an answer.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Waiting {
    pub invitation: Invitation,
    pub sender: Sender,
}

impl Waiting {
    pub fn is_for(&self, app: &SpaceApp) -> bool {
        self.invitation.offer.app == app.data_dir
    }
}

/// The invitations to spaces of any app this person has not answered yet.
/// The first time, this also makes the person's key pair, so others can invite them.
pub async fn waiting() -> Result<Vec<Waiting>, Error> {
    if signed_in_user().is_none() || load_own_access().is_none() {
        return Ok(Vec::new());
    }
    let (account, me) = mine().await?;
    let store = store()?;
    let mut found = Vec::new();
    for invitation in list_invitations(&*store, &WebCrypto, &me, &account.username).await? {
        let offer = &invitation.offer;
        let held = account.keyring.get(&offer.app, &offer.space_id);
        // A new key for a space comes in by itself (see `renewed_key`), unless its sender is unknown.
        let answered = held.is_some_and(|e| e.salt == offer.salt);
        if answered || (offer.renewal && held.is_none()) {
            continue;
        }
        let sender = match account.keyring.trust(&offer.from, &invitation.sender) {
            Trust::Known => Sender::Known,
            Trust::Changed => Sender::Doubtful,
            Trust::New => match normalize_username(&offer.from) {
                Ok(name) if person_key(&*store, &name).await?.as_ref() == Some(&invitation.sender) => Sender::New,
                _ => Sender::Doubtful,
            },
        };
        found.push(Waiting { invitation, sender });
    }
    Ok(found)
}

/// Puts the space into the account and takes the invitations to it away.
/// `app` is the one the space belongs to.
pub async fn accept(app: &'static SpaceApp, waiting: &Waiting) -> Result<(), Error> {
    let offer = &waiting.invitation.offer;
    let (account, me) = mine().await?;
    let token = load_own_access().ok_or(Error::Access)?;
    let file = open_data_store_of(app, &token).read(&space_path(&offer.space_id)).await?;
    let salt = file.and_then(|f| serde_json::from_str::<serde_json::Value>(&f.text).ok());
    let salt = salt.as_ref().and_then(|f| f["kdf"]["salt"].as_str());
    if salt != Some(offer.salt.as_str()) {
        return Err(other(tr(
            "Diese Einladung gilt nicht mehr: Inzwischen wurde gelöscht oder der Schlüssel erneuert. Lehne sie ab und \
             bitte um eine neue.",
            "This invitation is no longer valid: it was deleted or the key was renewed in the meantime. Decline it and ask for a new one.",
        )));
    }
    let raw = offer.raw_key().ok_or(Error::Decryption)?;
    accept_space(
        &offer.app,
        &offer.space_id,
        &raw,
        &offer.salt,
        &offer.space_name,
        &offer.from,
        &waiting.invitation.sender,
    )
    .await?;
    // Best effort: an answered one is not shown any more.
    clear_offers(&me, &account.username, &offer.app, &offer.space_id).await;
    Ok(())
}

pub async fn decline(waiting: &Waiting) -> Result<(), Error> {
    let (account, _) = mine().await?;
    remove_invitation(&*store()?, &account.username, &waiting.invitation.id).await
}

/// Removes every invitation to this space from this person's folder.
async fn clear_offers(me: &KeyPair, username: &str, app: &str, space_id: &str) {
    let Ok(store) = store() else { return };
    let Ok(all) = list_invitations(&*store, &WebCrypto, me, username).await else { return };
    for invitation in all.iter().filter(|i| i.offer.app == app && i.offer.space_id == space_id) {
        let _ = remove_invitation(&*store, username, &invitation.id).await;
    }
}

/// The new key of a space of this app, if someone who is in it (`members`, as
/// last seen) sent it: goes into the account and
/// onto this device. `salt` is the one in the space's file now.
pub async fn renewed_key(space_id: &str, salt: &str, members: &[Member]) -> Result<Option<StoredKey>, Error> {
    let (account, me) = mine().await?;
    let all = list_invitations(&*store()?, &WebCrypto, &me, &account.username).await?;
    let found = all.into_iter().find(|i| {
        let known = |name: &str| account.keyring.people.iter().any(|p| p.name == name && p.key == i.sender);
        let trusted = members.iter().any(|m| m.key.as_ref().map_or_else(|| known(&m.name), |k| *k == i.sender));
        let offer = &i.offer;
        trusted && offer.renewal && offer.app == app().data_dir && offer.space_id == space_id && offer.salt == salt
    });
    let Some(found) = found else { return Ok(None) };
    let raw = found.offer.raw_key().ok_or(Error::Decryption)?;
    let key = WebCrypto.import_key(&raw).await?;
    add_space(space_id, &raw, salt, &found.offer.space_name).await?;
    store_key(space_id, salt, &key).await;
    clear_offers(&me, &account.username, app().data_dir, space_id).await;
    Ok(Some(StoredKey { salt: salt.to_owned(), key }))
}

/// Who was in the space when this device last had it open; `key` is the one it had then.
pub async fn last_members<D: Doc>(space_id: &str, key: &StoredKey) -> Vec<Member> {
    let Some(copy) = load_copy(space_id).await else { return Vec::new() };
    let space = Space { id: space_id.to_owned(), key: key.key.clone() };
    open_copy::<_, D>(&WebCrypto, &space, &copy, 0).await.map(|(synced, _)| synced.members).unwrap_or_default()
}

// Inviting

/// Someone who can be invited.
#[derive(Clone, Debug)]
pub struct Person {
    pub name: String,
    pub key: PublicJwk,
    pub trust: Trust,
}

/// Looks up whom to invite; the errors say why it does not work.
pub async fn find_person(input: &str) -> Result<Person, Error> {
    let (account, _) = mine().await?;
    let name = normalize_username(input)?;
    if name == account.username {
        return Err(other(tr("Das bist du selbst.", "That is you.")));
    }
    let store = store()?;
    if store.read(&spaces_core::account::account_path(&name)).await?.is_none() {
        return Err(other(trf!(
            "Den Benutzernamen «{name}» gibt es nicht. Ist er richtig geschrieben?",
            "The username “{name}” does not exist. Is it spelled correctly?"
        )));
    }
    let key = person_key(&*store, &name).await?.ok_or_else(|| {
        other(trf!(
            "«{name}» kann noch nicht eingeladen werden: Dafür muss {name} die Apps seit der neusten Version einmal \
             angemeldet geöffnet haben.", "“{name}” cannot be invited yet: {name} first has to open the apps once while signed in, with the latest version."
        ))
    })?;
    let trust = account.keyring.trust(&name, &key);
    Ok(Person { name, key, trust })
}

/// The space's key from the account, if it is the one the space has now.
async fn space_key<D: Doc>(editor: SpaceEditor<D>) -> Result<(Account<CryptoKey>, KeyPair, Vec<u8>), Error> {
    let (account, me) = mine().await?;
    let (id, salt) = (editor.space.with_value(|s| s.id.clone()), editor.salt());
    let raw = account.keyring.get(app().data_dir, &id).filter(|e| e.salt == salt).and_then(|e| base64_to_bytes(&e.key));
    let raw = raw.ok_or_else(|| {
        other(tr(
            "Der Schlüssel ist noch nicht in deinem Konto. Lade die Seite neu.",
            "The key is not in your account yet. Reload the page.",
        ))
    })?;
    Ok((account, me, raw))
}

/// Invites the person and notes it in the space, for everyone in it.
pub async fn invite<D: Doc>(editor: SpaceEditor<D>, person: &Person) -> Result<(), Error> {
    let member = |m: &Member| m.name == person.name || m.key.as_ref() == Some(&person.key);
    if editor.synced.with_untracked(|s| s.members.iter().any(member)) {
        return Err(other(trf!("«{}» ist schon dabei.", "“{}” is already a member.", person.name)));
    }
    let (account, me, raw) = space_key(editor).await?;
    let store = store()?;
    let (now, salt) = (now_iso(), editor.salt());
    let (space_id, name) = (editor.space.with_value(|s| s.id.clone()), editor.name.get_untracked());
    // Invited once more: in place of the earlier one.
    let earlier =
        editor.synced.with_untracked(|s| s.invited.iter().find(|i| i.name == person.name).map(|i| i.id.clone()));
    let id = earlier.unwrap_or_else(|| WebCrypto.random_hex(8));
    let offer = offer(app().data_dir, &space_id, name.trim(), &raw, &salt, &account.username, &now, false);
    send_invitation(&*store, &WebCrypto, &me, &person.name, &person.key, &id, &offer).await?;
    let entry = Invited {
        id: id.clone(),
        name: person.name.clone(),
        key: person.key.clone(),
        by: account.username.clone(),
        at: now,
    };
    let noted = editor
        .change_people(move |_, invited| {
            invited.retain(|i| i.name != entry.name && i.id != entry.id);
            invited.push(entry.clone());
        })
        .await;
    if let Err(error) = noted {
        let _ = remove_invitation(&*store, &person.name, &id).await;
        return Err(error);
    }
    // Best effort: else the next time counts as the first again.
    let _ = remember_person(&person.name, &person.key).await;
    Ok(())
}

/// Takes an invitation back.
pub async fn withdraw<D: Doc>(editor: SpaceEditor<D>, invited: &Invited) -> Result<(), Error> {
    remove_invitation(&*store()?, &invited.name, &invited.id).await?;
    let id = invited.id.clone();
    editor.change_people(move |_, list| list.retain(|i| i.id != id)).await
}

/// After deleting a space: nobody needs its invitations any more.
pub async fn withdraw_all(invited: &[Invited]) {
    let Ok(store) = store() else { return };
    for entry in invited {
        let _ = remove_invitation(&*store, &entry.name, &entry.id).await;
    }
}

/// Which of these invitations are answered already (or were taken away).
pub async fn answered(invited: &[Invited]) -> Vec<String> {
    let Ok(store) = store() else { return Vec::new() };
    let checked = join_all(invited.iter().map(async |i| {
        let open = invitation_ids(&*store, &i.name).await.map(|ids| ids.contains(&i.id)).unwrap_or(true);
        (!open).then(|| i.id.clone())
    }))
    .await;
    checked.into_iter().flatten().collect()
}

// A new key

/// Those who get a new key, with the public key to send it to, and the names of those who cannot.
pub struct Staying {
    members: Vec<(Member, PublicJwk)>,
    /// With whether the invitation is answered: accepted, but the space not opened yet, or declined.
    invited: Vec<(Invited, bool)>,
    pub missing: Vec<String>,
}

/// Who stays in the space without `removed`, as far as their keys can be
/// trusted: the key kept for the username must be the one in the space's list
/// and the one this account knows.
pub async fn staying<D: Doc>(editor: SpaceEditor<D>, removed: Option<&str>) -> Result<Staying, Error> {
    let (account, _) = mine().await?;
    let me = account.keyring.account_id.clone();
    let store = store()?;
    let (members, invited) = editor.synced.with_untracked(|s| (s.members.clone(), s.invited.clone()));
    let others: Vec<Member> = members.into_iter().filter(|m| m.id != me && removed != Some(m.id.as_str())).collect();
    let keys = join_all(others.iter().map(async |m| match normalize_username(&m.name) {
        Ok(name) if name == m.name => person_key(&*store, &name).await,
        _ => Ok(None),
    }))
    .await;
    let mut staying = Staying { members: Vec::new(), invited: Vec::new(), missing: Vec::new() };
    for (member, key) in others.into_iter().zip(keys) {
        let trusted = key?.filter(|key| {
            member.key.as_ref().is_none_or(|k| k == key) && account.keyring.trust(&member.name, key) != Trust::Changed
        });
        match trusted {
            Some(key) => staying.members.push((Member { key: Some(key.clone()), ..member }, key)),
            None => staying.missing.push(member.name),
        }
    }
    let answered = answered(&invited).await;
    staying.invited = invited
        .into_iter()
        .map(|i| {
            let done = answered.contains(&i.id);
            (i, done)
        })
        .collect();
    Ok(staying)
}

/// The new key, to put into this person's account (see [`renew`]).
#[derive(Clone)]
pub struct NewKey {
    pub space_id: String,
    pub raw: Vec<u8>,
    pub salt: String,
    pub name: String,
}

/// Gives the space a new key and sends it to those who stay. `removed` is the
/// id of the member who is to be out. The new key is not in this person's
/// account yet: that comes right after, and can be tried again.
pub async fn renew<D: Doc>(editor: SpaceEditor<D>, staying: Staying, removed: Option<String>) -> Result<NewKey, Error> {
    let (account, me) = mine().await?;
    let own = own_member().await.ok_or(Error::Access)?;
    let store = store()?;
    let kdf = random_key_params(&WebCrypto);
    let (raw, key) = new_random_key(&WebCrypto).await?;
    let (space_id, name) = (editor.space.with_value(|s| s.id.clone()), editor.name.get_untracked());
    let offer_with = |renewal: bool| {
        offer(app().data_dir, &space_id, name.trim(), &raw, &kdf.salt, &account.username, &now_iso(), renewal)
    };
    // First the key for the others, then the space: nobody is locked out if it stops in between.
    let renewal = offer_with(true);
    let sent = join_all(staying.members.iter().map(async |(member, to)| {
        let id = WebCrypto.random_hex(8);
        let result = send_invitation(&*store, &WebCrypto, &me, &member.name, to, &id, &renewal).await;
        (member.name.clone(), id, result)
    }))
    .await;
    let take_back = async || {
        for (name, id, _) in &sent {
            let _ = remove_invitation(&*store, name, id).await;
        }
    };
    if let Some(error) = sent.iter().find_map(|(_, _, result)| result.as_ref().err().cloned()) {
        take_back().await;
        return Err(error);
    }
    let mut members: Vec<Member> = staying.members.iter().map(|(member, _)| member.clone()).collect();
    members.push(own);
    members.sort_by(|a, b| a.name.cmp(&b.name));
    let result = editor
        .with_repository(async |space, revision| {
            // The newest version: someone may have saved, or come in, meanwhile.
            let data = editor.store.get_value();
            let base = load_space::<_, D>(&*data, &WebCrypto, &space, revision).await?.ok_or(Error::MissingSpace)?;
            let expected = |m: &Member| removed.as_ref() == Some(&m.id) || members.iter().any(|k| k.id == m.id);
            if !base.members.iter().all(|m| expected(m) || staying.missing.contains(&m.name)) {
                return Err(Error::Conflict);
            }
            let (members, invited) = (members.clone(), staying.invited.iter().map(|(i, _)| i.clone()).collect());
            rekey_space(&*data, &WebCrypto, &space, &base, key.clone(), &kdf, members, invited, &now_iso()).await
        })
        .await;
    let name = match result {
        Ok(name) => name,
        Err(error) => {
            take_back().await;
            return Err(if error == Error::Conflict {
                editor.refresh();
                other(tr(
                    "Inzwischen hat jemand etwas geändert. Versuch es gleich noch einmal.",
                    "Someone has changed something in the meantime. Try again in a moment.",
                ))
            } else {
                error
            });
        }
    };
    store_key(&space_id, &kdf.salt, &key).await;
    // Open invitations hold the old key: replaced by the new one.
    // Who accepted already has the space, so gets it as a renewal; who declined is not asked again.
    for (entry, answered) in &staying.invited {
        let fresh = offer_with(*answered);
        let _ = send_invitation(&*store, &WebCrypto, &me, &entry.name, &entry.key, &entry.id, &fresh).await;
    }
    Ok(NewKey { space_id: space_id.clone(), raw: raw.clone(), salt: kdf.salt.clone(), name })
}
