//! One space in the data repository: the file format (only the key
//! parameters are readable, the content is encrypted), loading and saving with
//! merging, and the repair after a file was deleted, damaged or reset.
//!
//! The file format is the one the meal planner introduced for households
//! (`households/<id>.json`, field `householdId`); only the format name and the
//! field of the content differ between apps (see [`SpaceDocument`]).

use crate::lang::tr;
use crate::trf;
use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

use crate::Error;
use crate::account::normalize_username;
use crate::crypto::{Crypto, KdfParams, PublicJwk, decrypt_text, encrypt_text};
use crate::encoding::is_base64;
use crate::pictures::Picture;
use crate::plain_name::only_removed_name;
use crate::store::{DataStore, HISTORY_PAGE_SIZE};
use crate::validation::{ValidationIssue, is_hex_id, js_length};

pub const SPACE_FORMAT_VERSION: u32 = 1;
/// Longest name of a space, in characters as JavaScript counts them.
pub const MAX_NAME: usize = 100;

/// A fresh id for a new space: 16 hex digits.
pub fn new_space_id(crypto: &impl Crypto) -> String {
    crypto.random_hex(8)
}

/// A name for a copy of the space `name` that none of the `taken` names has:
/// «Budget 2027 (Kopie)», then «Budget 2027 (Kopie 2)». A copy of a copy counts on.
pub fn copy_name(name: &str, taken: &[String]) -> String {
    let name = name.trim();
    let is_count = |c: &str| c.is_empty() || c.strip_prefix(' ').is_some_and(|n| n.parse::<u32>().is_ok());
    // Whichever language the first copy was made in.
    let original = name
        .strip_suffix(')')
        .and_then(|n| [" (Kopie", " (copy"].into_iter().find_map(|mark| n.rsplit_once(mark)))
        .filter(|(_, count)| is_count(count))
        .map_or(name, |(original, _)| original);
    let numbered = |n: usize| {
        let suffix = if n == 1 { tr(" (Kopie)", " (copy)").to_owned() } else { trf!(" (Kopie {n})", " (copy {n})") };
        let mut start = original.to_owned();
        while js_length(&start) + js_length(&suffix) > MAX_NAME {
            start.pop();
        }
        format!("{}{suffix}", start.trim_end()).trim_start().to_owned()
    };
    // One more than there are names: at least one of them is free.
    (1..=taken.len() + 1).map(numbered).find(|n| !taken.iter().any(|t| t.trim() == n)).unwrap_or_else(|| numbered(1))
}

/// What an app keeps in a space.
pub trait SpaceDocument: Clone + PartialEq + Serialize + DeserializeOwned + 'static {
    /// Written as `format` into the file and bound to the ciphertext, e.g. `meal-plan-household`.
    const FILE_FORMAT: &'static str;
    /// The field of the encrypted content that holds the document, e.g. `plan`.
    const CONTENT_KEY: &'static str;
    /// Goes up by one with every new field of the document. An app that is still open in an
    /// older version would lose the field with its next save, so it refuses newer documents.
    /// Starts at 2: apps that only know 1 write the space's name in plain text.
    const VERSION: u64 = 2;

    /// Checks and normalizes the document read from a file.
    fn validate(value: Value) -> Result<Self, Vec<ValidationIssue>>;

    /// Combines two people's changes made from the same `base` (three-way merge).
    fn merge(base: &Self, mine: &Self, theirs: &Self) -> Self;

    /// `mine` with fresh ids for its new entries whose id `theirs` uses for something
    /// else, for documents whose ids are counted up.
    fn separate_new_ids(_base: &Self, mine: &Self, _theirs: &Self) -> Self {
        mine.clone()
    }

    /// Checks a document being edited; only valid documents are saved.
    fn check(&self) -> Result<Self, Vec<ValidationIssue>> {
        Self::validate(serde_json::to_value(self).expect("documents serialize"))
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Cipher {
    /// Always `AES-GCM`.
    pub name: String,
    pub iv: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SpaceFile {
    pub format: String,
    pub format_version: u32,
    #[serde(rename = "householdId")]
    pub space_id: String,
    pub kdf: KdfParams,
    pub cipher: Cipher,
    pub data: String,
    /// The name in plain text, only in older files (see [`crate::plain_name`]).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
}

/// Someone who opened the space (since its key was last renewed), by account.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Member {
    /// The account's id (see `account::Keyring::account_id`): stays when the username changes.
    pub id: String,
    /// The username, as the account last told it.
    pub name: String,
    /// Their public key (see [`crate::invites`]); None until they opened the space with an app that has one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub key: Option<PublicJwk>,
    /// Their profile picture, if they have one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub picture: Option<Picture>,
}

/// Someone invited to the space who has not opened it yet.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Invited {
    /// The id of the invitation (see [`crate::invites`]).
    pub id: String,
    /// The username it is for.
    pub name: String,
    /// The public key it is encrypted for.
    pub key: PublicJwk,
    /// Who sent it (username).
    pub by: String,
    /// ISO 8601
    pub at: String,
}

/// The invitations that are still open once `member` is in.
fn without(invited: &[Invited], member: Option<&Member>) -> Vec<Invited> {
    let joined = |i: &&Invited| !member.is_some_and(|m| m.name == i.name || m.key.as_ref() == Some(&i.key));
    invited.iter().filter(joined).cloned().collect()
}

/// Whether nobody but `me` is in the space. Such a space is deleted, not left:
/// it would stay behind with nobody who can open it.
pub fn is_alone(members: &[Member], me: Option<&Member>) -> bool {
    match me {
        Some(me) => members.iter().all(|m| m.id == me.id),
        None => members.len() <= 1,
    }
}

/// Both lists in one: everyone in either; for someone in both, the name `mine` gives.
fn merge_members(theirs: &[Member], mine: &[Member]) -> Vec<Member> {
    let mut merged: Vec<Member> = theirs.iter().filter(|t| !mine.iter().any(|m| m.id == t.id)).cloned().collect();
    merged.extend(mine.iter().cloned());
    merged.sort_by(|a, b| a.name.cmp(&b.name));
    merged
}

/// `members` with `member` in it, under their current name; None if it is in already like that.
/// Without a key in `member`, the one in the list stays.
pub fn with_member(members: &[Member], member: &Member) -> Option<Vec<Member>> {
    let mut member = member.clone();
    if member.key.is_none() {
        member.key = members.iter().find(|m| m.id == member.id).and_then(|m| m.key.clone());
    }
    if members.contains(&member) {
        return None;
    }
    Some(merge_members(members, &[member]))
}

/// What is encrypted.
#[derive(Clone, Debug, PartialEq)]
pub struct SpaceContent<D> {
    pub document: D,
    /// The space's name, chosen by its people. Empty in files from before
    /// names were kept here (their name was in the registry).
    pub name: String,
    pub saved_at: String,
    /// Counts up with every save. It is encrypted with the document, so nobody
    /// without the passphrase can forge it: a device that has seen revision n
    /// rejects any file with a lower one. Files from before it was added count as 0.
    pub revision: u64,
    /// The last version of a space one of its people deleted (see [`delete_space`]).
    pub deleted: bool,
    /// Who opened the space since its key was last renewed (see [`rekey_space`]).
    pub members: Vec<Member>,
    /// Who is invited and has not opened it yet.
    pub invited: Vec<Invited>,
    /// The [`EditStamp::editor`] that saved it; empty if none did (or an older app version).
    pub saved_by: String,
}

/// Where the spaces' files are (the name comes from the meal planner).
pub const SPACES_DIR: &str = "households";

pub fn space_path(space_id: &str) -> String {
    format!("{SPACES_DIR}/{space_id}.json")
}

fn invalid(path: &str, message: &str) -> Error {
    Error::InvalidSpaceFile(vec![ValidationIssue::new(path, message)])
}

pub fn parse_space_file<D: SpaceDocument>(text: &str, expected_id: &str) -> Result<SpaceFile, Error> {
    let raw: Value = serde_json::from_str(text).map_err(|_| invalid("", tr("Kein gültiges JSON", "Not valid JSON")))?;
    let file: SpaceFile = serde_json::from_value(raw)
        .map_err(|e| invalid("", &trf!("Ungültiges Format ({e})", "Invalid format ({e})")))?;
    let mut issues = Vec::new();
    let mut check = |ok: bool, path: &str, message: &str| {
        if !ok {
            issues.push(ValidationIssue::new(path, message));
        }
    };
    check(file.format == D::FILE_FORMAT, "format", tr("Unbekanntes Format", "Unknown format"));
    check(file.format_version == SPACE_FORMAT_VERSION, "formatVersion", tr("Unbekannte Version", "Unknown version"));
    check(is_hex_id(&file.space_id), "householdId", tr("Ungültige ID", "Invalid ID"));
    check(
        file.kdf.name == "PBKDF2" && file.kdf.hash == "SHA-256",
        "kdf",
        tr("Unbekanntes Verfahren", "Unknown method"),
    );
    check(
        (1000..=10_000_000).contains(&file.kdf.iterations),
        "kdf.iterations",
        tr("Ungültige Anzahl Durchgänge", "Invalid number of rounds"),
    );
    check(is_base64(&file.kdf.salt), "kdf.salt", tr("Kein base64", "Not base64"));
    check(file.cipher.name == "AES-GCM", "cipher.name", tr("Unbekanntes Verfahren", "Unknown method"));
    check(is_base64(&file.cipher.iv), "cipher.iv", tr("Kein base64", "Not base64"));
    check(is_base64(&file.data), "data", tr("Kein base64", "Not base64"));
    if !issues.is_empty() {
        return Err(Error::InvalidSpaceFile(issues));
    }
    if file.name.as_deref().is_some_and(|n| n.trim().is_empty() || js_length(n) > MAX_NAME) {
        return Err(invalid("name", tr("Ungültiger Name", "Invalid name")));
    }
    if file.space_id != expected_id {
        return Err(invalid("householdId", tr("Gehört zu einem anderen Bereich", "Belongs to another space")));
    }
    Ok(file)
}

pub fn serialize_space_file(file: &SpaceFile) -> String {
    format!("{}\n", serde_json::to_string_pretty(file).expect("files serialize"))
}

/// The ciphertext is bound to the app and the space, so a file copied to another space cannot be opened there.
fn context<D: SpaceDocument>(space_id: &str) -> String {
    format!("{}:v{SPACE_FORMAT_VERSION}:{space_id}", D::FILE_FORMAT)
}

pub async fn encrypt_space<C: Crypto, D: SpaceDocument>(
    crypto: &C,
    key: &C::Key,
    kdf: &KdfParams,
    space_id: &str,
    content: &SpaceContent<D>,
) -> Result<SpaceFile, Error> {
    let mut fields = Map::new();
    fields.insert(D::CONTENT_KEY.into(), serde_json::to_value(&content.document).expect("documents serialize"));
    if !content.name.is_empty() {
        fields.insert("name".into(), content.name.clone().into());
    }
    if D::VERSION > 1 {
        fields.insert("documentVersion".into(), D::VERSION.into());
    }
    fields.insert("savedAt".into(), content.saved_at.clone().into());
    fields.insert("revision".into(), content.revision.into());
    if content.deleted {
        fields.insert("deleted".into(), true.into());
    }
    if !content.members.is_empty() {
        fields.insert("members".into(), serde_json::to_value(&content.members).expect("members serialize"));
    }
    if !content.invited.is_empty() {
        fields.insert("invited".into(), serde_json::to_value(&content.invited).expect("invitations serialize"));
    }
    if !content.saved_by.is_empty() {
        fields.insert("savedBy".into(), content.saved_by.clone().into());
    }
    let text = Value::Object(fields).to_string();
    let encrypted = encrypt_text(crypto, key, &text, &context::<D>(space_id)).await?;
    Ok(SpaceFile {
        format: D::FILE_FORMAT.into(),
        format_version: SPACE_FORMAT_VERSION,
        space_id: space_id.into(),
        kdf: kdf.clone(),
        cipher: Cipher { name: "AES-GCM".into(), iv: encrypted.iv },
        data: encrypted.data,
        name: None,
    })
}

/// Decrypts and validates; `Error::Decryption` for a wrong key, `Error::InvalidSpaceFile` for bad content.
pub async fn decrypt_space<C: Crypto, D: SpaceDocument>(
    crypto: &C,
    key: &C::Key,
    file: &SpaceFile,
) -> Result<SpaceContent<D>, Error> {
    let text = decrypt_text(crypto, key, &file.cipher.iv, &file.data, &context::<D>(&file.space_id)).await?;
    let mut raw: Value =
        serde_json::from_str(&text).map_err(|_| invalid("", tr("Kein gültiges JSON", "Not valid JSON")))?;
    if raw.get("documentVersion").and_then(Value::as_u64).is_some_and(|v| v > D::VERSION) {
        return Err(Error::Other(
            tr(
                "Das wurde mit einer neueren Version der App gespeichert. Lade die App neu.",
                "This was saved with a newer version of the app. Reload the app.",
            )
            .into(),
        ));
    }
    let document = D::validate(raw.get_mut(D::CONTENT_KEY).map(Value::take).unwrap_or(Value::Null))
        .map_err(Error::InvalidSpaceFile)?;
    let revision = raw
        .get("revision")
        .and_then(Value::as_f64)
        .filter(|r| r.fract() == 0.0 && *r >= 0.0 && *r <= 9_007_199_254_740_991.0)
        .map_or(0, |r| r as u64);
    let saved_at = raw.get("savedAt").and_then(Value::as_str).unwrap_or("").to_owned();
    let name = raw.get("name").and_then(Value::as_str).map(str::trim).unwrap_or("");
    let name = if js_length(name) <= MAX_NAME { name.to_owned() } else { String::new() };
    let deleted = raw.get("deleted").and_then(Value::as_bool).unwrap_or(false);
    // Only a list for those who see it: a broken one is left out, not an error.
    let members = raw
        .get_mut("members")
        .map(Value::take)
        .and_then(|m| serde_json::from_value::<Vec<Member>>(m).ok())
        .unwrap_or_default()
        .into_iter()
        .filter(|m| is_hex_id(&m.id) && !m.name.is_empty() && m.name.len() <= 60)
        .map(|m| Member { key: m.key.filter(PublicJwk::is_valid), picture: m.picture.filter(Picture::is_valid), ..m })
        .collect();
    let invited = raw
        .get_mut("invited")
        .map(Value::take)
        .and_then(|i| serde_json::from_value::<Vec<Invited>>(i).ok())
        .unwrap_or_default()
        .into_iter()
        // The name becomes part of a path.
        .filter(|i| is_hex_id(&i.id) && normalize_username(&i.name).is_ok_and(|n| n == i.name) && i.key.is_valid())
        .collect();
    let saved_by = raw.get("savedBy").and_then(Value::as_str).filter(|id| is_hex_id(id)).unwrap_or("").to_owned();
    Ok(SpaceContent { document, name, saved_at, revision, deleted, members, invited, saved_by })
}

// Loading and saving. Saving never overwrites a change made elsewhere: on a
// conflict the latest version is loaded, both changes are merged and the
// result is saved on top.

/// A space this device can open.
#[derive(Clone, Debug)]
pub struct Space<K> {
    pub id: String,
    pub key: K,
}

/// The state last read from or written to the repository.
#[derive(Clone, Debug, PartialEq)]
pub struct Synced<D> {
    pub document: D,
    /// Empty if the file has none yet.
    pub name: String,
    pub sha: String,
    pub saved_at: String,
    pub kdf: KdfParams,
    pub revision: u64,
    /// The file still has the name in plain text: saving once takes it out.
    pub has_plain_name: bool,
    /// Who opened the space since its key was last renewed.
    pub members: Vec<Member>,
    /// Who is invited and has not opened it yet.
    pub invited: Vec<Invited>,
    /// The [`EditStamp::editor`] that saved it; empty if none did (or an older app version).
    pub saved_by: String,
}

const MAX_ATTEMPTS: u32 = 4;

pub async fn read_space_file<D: SpaceDocument>(
    store: &impl DataStore,
    space_id: &str,
) -> Result<Option<(SpaceFile, String)>, Error> {
    let Some(remote) = store.read(&space_path(space_id)).await? else { return Ok(None) };
    Ok(Some((parse_space_file::<D>(&remote.text, space_id)?, remote.sha)))
}

/// Decrypts a file that was read; `Error::Rollback` if it is older than
/// `min_revision`, `Error::Deleted` if one of the space's people deleted it.
pub async fn open_space_file<C: Crypto, D: SpaceDocument>(
    crypto: &C,
    space: &Space<C::Key>,
    file: &SpaceFile,
    sha: &str,
    min_revision: u64,
) -> Result<Synced<D>, Error> {
    let content = decrypt_space::<C, D>(crypto, &space.key, file).await?;
    if content.revision < min_revision {
        return Err(Error::Rollback { found: content.revision, expected: min_revision });
    }
    if content.deleted {
        return Err(Error::Deleted);
    }
    Ok(Synced {
        document: content.document,
        name: content.name,
        sha: sha.to_owned(),
        saved_at: content.saved_at,
        kdf: file.kdf.clone(),
        revision: content.revision,
        has_plain_name: file.name.is_some(),
        members: content.members,
        invited: content.invited,
        saved_by: content.saved_by,
    })
}

pub async fn load_space<C: Crypto, D: SpaceDocument>(
    store: &impl DataStore,
    crypto: &C,
    space: &Space<C::Key>,
    min_revision: u64,
) -> Result<Option<Synced<D>>, Error> {
    let Some((file, sha)) = read_space_file::<D>(store, &space.id).await? else { return Ok(None) };
    open_space_file(crypto, space, &file, &sha, min_revision).await.map(Some)
}

/// Creates the space's file. `Error::Conflict` if it exists already.
pub async fn create_space<C: Crypto, D: SpaceDocument>(
    store: &impl DataStore,
    crypto: &C,
    space: &Space<C::Key>,
    kdf: &KdfParams,
    name: &str,
    document: D,
    now: &str,
) -> Result<Synced<D>, Error> {
    create_space_with(store, crypto, space, kdf, name, document, Vec::new(), now).await
}

/// [`create_space`] with its first members.
#[allow(clippy::too_many_arguments)]
pub async fn create_space_with<C: Crypto, D: SpaceDocument>(
    store: &impl DataStore,
    crypto: &C,
    space: &Space<C::Key>,
    kdf: &KdfParams,
    name: &str,
    document: D,
    members: Vec<Member>,
    now: &str,
) -> Result<Synced<D>, Error> {
    let content = SpaceContent {
        document,
        name: name.trim().to_owned(),
        saved_at: now.to_owned(),
        revision: 1,
        deleted: false,
        members,
        invited: Vec::new(),
        saved_by: String::new(),
    };
    let file = encrypt_space(crypto, &space.key, kdf, &space.id, &content).await?;
    let message = format!("Bereich {} eingerichtet", space.id);
    let sha = store.write(&space_path(&space.id), &serialize_space_file(&file), None, &message).await?;
    Ok(Synced {
        document: content.document,
        name: content.name,
        sha,
        saved_at: content.saved_at,
        kdf: kdf.clone(),
        revision: 1,
        has_plain_name: false,
        members: content.members,
        invited: content.invited,
        saved_by: content.saved_by,
    })
}

pub struct SaveResult<D> {
    pub synced: Synced<D>,
    /// True if changes made elsewhere were merged in.
    pub merged: bool,
}

/// Who made edits and when, to tell on a conflict what is newer.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct EditStamp {
    /// Random id (16 hex digits) of the open editor; empty if it is not known.
    pub editor: String,
    /// When the last edit was made (ISO 8601).
    pub at: String,
}

/// The edits from `base` to `mine` on top of `latest`. If both sides changed the
/// same, the newer counts: `latest` if it was saved after the last edit.
pub fn merge_edits<D: SpaceDocument>(base: &D, mine: &D, edited_at: &str, latest: &Synced<D>) -> D {
    // Timestamps as `Date.toISOString()` writes them sort like the times.
    if latest.saved_at.as_str() > edited_at {
        // The ids of what is saved stay, also where it counts more: others refer to them.
        D::merge(base, &latest.document, &D::separate_new_ids(base, mine, &latest.document))
    } else {
        D::merge(base, mine, &latest.document)
    }
}

/// Whether there is something in `latest` that people did not do here, so they
/// should be told: another document or name than in `before`, the state last
/// seen. `is_own` tells the editors of this device (see [`Synced::saved_by`]):
/// one of them may have saved without hearing back, because the app was closed.
pub fn changed_elsewhere<D: SpaceDocument>(
    before: &Synced<D>,
    latest: &Synced<D>,
    is_own: impl Fn(&str) -> bool,
) -> bool {
    if latest.document == before.document && latest.name == before.name {
        return false; // only the members, the invitations or the file itself
    }
    // With more than one save in between, the others may have come from elsewhere.
    let one_save = latest.revision == before.revision + 1;
    !(one_save && !latest.saved_by.is_empty() && is_own(&latest.saved_by))
}

/// The version that `edit.editor` itself saved on top of `base`, if it did
/// without knowing: the app was closed or the connection lost before the
/// answer came. `latest` is the newest version.
async fn own_save<C: Crypto, D: SpaceDocument>(
    store: &impl DataStore,
    crypto: &C,
    space: &Space<C::Key>,
    base: &Synced<D>,
    edit: &EditStamp,
    latest: &Synced<D>,
) -> Result<Option<(D, String, String)>, Error> {
    if edit.editor.is_empty() || latest.revision <= base.revision {
        return Ok(None);
    }
    // Also if it was merged onto someone else's version and so came later. Only without newer
    // edits: those were made without the other changes in it and would undo them.
    if latest.saved_by == edit.editor && edit.at < latest.saved_at {
        return Ok(Some((latest.document.clone(), latest.name.clone(), latest.saved_at.clone())));
    }
    // Every save counts the revision up by one, so its place in the history is known.
    let revision = base.revision + 1;
    if latest.revision == revision {
        let own = latest.saved_by == edit.editor;
        return Ok(own.then(|| (latest.document.clone(), latest.name.clone(), latest.saved_at.clone())));
    }
    let behind = (latest.revision - revision) as usize;
    let path = space_path(&space.id);
    let commits = store.history(&path, behind / HISTORY_PAGE_SIZE + 1).await?;
    // The admin area taking out a plain name was no save.
    let mut saves = commits.iter().filter(|c| !only_removed_name(&c.title));
    let Some(commit) = saves.nth(behind % HISTORY_PAGE_SIZE) else { return Ok(None) };
    let Some(text) = store.read_at(&path, &commit.sha).await? else { return Ok(None) };
    // Not readable, e.g. from before a new key: then it says nothing.
    let Ok(file) = parse_space_file::<D>(&text, &space.id) else { return Ok(None) };
    let Ok(content) = decrypt_space::<C, D>(crypto, &space.key, &file).await else { return Ok(None) };
    let own = content.revision == revision && content.saved_by == edit.editor;
    Ok(own.then_some((content.document, content.name, content.saved_at)))
}

/// `document` and `name`, edited on top of `base`, brought onto `latest`.
/// Edits that were saved already are not applied again, or they would undo
/// what was changed after them. Otherwise see [`merge_edits`].
#[allow(clippy::too_many_arguments)]
pub async fn rebase_edits<C: Crypto, D: SpaceDocument>(
    store: &impl DataStore,
    crypto: &C,
    space: &Space<C::Key>,
    base: &Synced<D>,
    document: &D,
    name: &str,
    edit: &EditStamp,
    latest: &Synced<D>,
) -> Result<(D, String), Error> {
    if base.sha == latest.sha {
        return Ok((document.clone(), name.to_owned()));
    }
    let own = own_save(store, crypto, space, base, edit, latest).await?;
    let (base_document, base_name) = match &own {
        Some((_, _, saved_at)) if edit.at <= *saved_at => return Ok((latest.document.clone(), latest.name.clone())),
        Some((document, name, _)) => (document, name),
        None => (&base.document, &base.name),
    };
    let renamed_later = latest.name != *base_name && latest.saved_at > edit.at;
    let name = if name.trim() == base_name || renamed_later { latest.name.clone() } else { name.to_owned() };
    Ok((merge_edits(base_document, document, &edit.at, latest), name))
}

/// [`save_space_with`] for edits made just now.
#[allow(clippy::too_many_arguments)]
pub async fn save_space<C: Crypto, D: SpaceDocument>(
    store: &impl DataStore,
    crypto: &C,
    space: &Space<C::Key>,
    base: &Synced<D>,
    name: &str,
    document: D,
    joining: Option<&Member>,
    now: &str,
) -> Result<SaveResult<D>, Error> {
    let edit = EditStamp { editor: String::new(), at: now.to_owned() };
    save_space_with(store, crypto, space, base, name, document, joining, &edit, now).await
}

/// Saves `document` under `name` on top of `base`. Changed elsewhere in the
/// meantime: both changes are merged (see [`rebase_edits`]); the name only if it was changed here.
/// `joining` is added to the members, if missing.
#[allow(clippy::too_many_arguments)]
pub async fn save_space_with<C: Crypto, D: SpaceDocument>(
    store: &impl DataStore,
    crypto: &C,
    space: &Space<C::Key>,
    base: &Synced<D>,
    name: &str,
    document: D,
    joining: Option<&Member>,
    edit: &EditStamp,
    now: &str,
) -> Result<SaveResult<D>, Error> {
    let with_joining =
        |members: &[Member]| joining.and_then(|m| with_member(members, m)).unwrap_or_else(|| members.to_vec());
    let mut current = base.clone();
    let mut next = document;
    let mut name = name.trim().to_owned();
    let mut members = with_joining(&base.members);
    let mut invited = without(&base.invited, joining);
    let mut merged = false;
    let path = space_path(&space.id);
    let message = format!("Bereich {} aktualisiert", space.id);
    for attempt in 1.. {
        let content = SpaceContent {
            document: next.clone(),
            name: name.clone(),
            saved_at: now.to_owned(),
            revision: current.revision + 1,
            deleted: false,
            members: members.clone(),
            invited: invited.clone(),
            saved_by: edit.editor.clone(),
        };
        let file = encrypt_space(crypto, &space.key, &current.kdf, &space.id, &content).await?;
        match store.write(&path, &serialize_space_file(&file), Some(&current.sha), &message).await {
            Ok(sha) => {
                let synced = Synced {
                    document: next,
                    name,
                    sha,
                    saved_at: content.saved_at,
                    kdf: current.kdf,
                    revision: content.revision,
                    has_plain_name: false,
                    members,
                    invited,
                    saved_by: content.saved_by,
                };
                return Ok(SaveResult { synced, merged });
            }
            Err(Error::Conflict) if attempt < MAX_ATTEMPTS => {
                // An old version written back must not be merged into the document.
                let latest =
                    load_space::<C, D>(store, crypto, space, current.revision).await?.ok_or(Error::MissingSpace)?;
                (next, name) = rebase_edits(store, crypto, space, &current, &next, &name, edit, &latest).await?;
                // Each side is valid, but both together may not be, and nobody could open that file any more.
                next = next.check().map_err(|_| {
                    Error::Other(
                        tr("Auf einem anderen Gerät wurde etwas geändert, das nicht zu deiner letzten Änderung passt. \
                         Mach sie rückgängig, dann wird wieder gespeichert.", "Something was changed on another device that does not fit your last change. Undo it, then saving continues.")
                            .into(),
                    )
                })?;
                // Not the ones known here: someone may have left meanwhile.
                members = with_joining(&latest.members);
                invited = without(&latest.invited, joining);
                // Its own save, only the answer was missing: nobody else changed anything.
                merged |= changed_elsewhere(&current, &latest, |editor| editor == edit.editor);
                let nothing_left = next == latest.document
                    && name == latest.name
                    && members == latest.members
                    && invited == latest.invited
                    && !latest.has_plain_name;
                if nothing_left {
                    return Ok(SaveResult { synced: latest, merged });
                }
                current = latest;
            }
            Err(error) => return Err(error),
        }
    }
    unreachable!("the loop returns")
}

/// Changes who is in the space or invited, on top of the newest version.
/// `change` is applied again if someone saved meanwhile; its error ends it.
pub async fn change_people<C: Crypto, D: SpaceDocument>(
    store: &impl DataStore,
    crypto: &C,
    space: &Space<C::Key>,
    min_revision: u64,
    now: &str,
    change: impl Fn(&mut Vec<Member>, &mut Vec<Invited>) -> Result<(), Error>,
) -> Result<Synced<D>, Error> {
    for attempt in 1.. {
        // Always from the newest version: another one may just have left, too.
        let current = load_space::<C, D>(store, crypto, space, min_revision).await?.ok_or(Error::MissingSpace)?;
        let (mut members, mut invited) = (current.members, current.invited);
        change(&mut members, &mut invited)?;
        let content = SpaceContent {
            document: current.document,
            name: current.name,
            saved_at: now.to_owned(),
            revision: current.revision + 1,
            deleted: false,
            members,
            invited,
            saved_by: String::new(),
        };
        let file = encrypt_space(crypto, &space.key, &current.kdf, &space.id, &content).await?;
        let message = format!("Bereich {} aktualisiert", space.id);
        match store.write(&space_path(&space.id), &serialize_space_file(&file), Some(&current.sha), &message).await {
            Ok(sha) => {
                return Ok(Synced {
                    document: content.document,
                    name: content.name,
                    sha,
                    saved_at: content.saved_at,
                    kdf: current.kdf,
                    revision: content.revision,
                    has_plain_name: false,
                    members: content.members,
                    invited: content.invited,
                    saved_by: content.saved_by,
                });
            }
            Err(Error::Conflict) if attempt < MAX_ATTEMPTS => {}
            Err(error) => return Err(error),
        }
    }
    unreachable!("the loop returns")
}

/// Takes `me` out of the space's members, so the others see who is still in it.
/// `Error::LastMember` if nobody else is (any more).
pub async fn leave_space<C: Crypto, D: SpaceDocument>(
    store: &impl DataStore,
    crypto: &C,
    space: &Space<C::Key>,
    min_revision: u64,
    me: &Member,
    now: &str,
) -> Result<(), Error> {
    change_people::<C, D>(store, crypto, space, min_revision, now, |members, _| {
        if is_alone(members, Some(me)) {
            return Err(Error::LastMember);
        }
        members.retain(|m| m.id != me.id);
        Ok(())
    })
    .await
    .map(|_| ())
}

// Deleting a space, for everyone in it. Anyone with a token could remove the
// file, so a missing file alone does not say whether its people meant it: the
// last version is marked as deleted inside the ciphertext first, which only
// someone with the passphrase can do. Devices that open the space later find
// that version in the history and know it was deleted on purpose.

/// Deletes the space: writes a last version marked as deleted on top of
/// `base` (or of a newer one, if someone saved meanwhile), then removes the file.
pub async fn delete_space<C: Crypto, D: SpaceDocument>(
    store: &impl DataStore,
    crypto: &C,
    space: &Space<C::Key>,
    base: &Synced<D>,
    now: &str,
) -> Result<(), Error> {
    let path = space_path(&space.id);
    let mut current = base.clone();
    for attempt in 1.. {
        let content = SpaceContent {
            document: current.document.clone(),
            name: current.name.clone(),
            saved_at: now.to_owned(),
            revision: current.revision + 1,
            deleted: true,
            members: current.members.clone(),
            invited: Vec::new(),
            saved_by: String::new(),
        };
        let file = encrypt_space(crypto, &space.key, &current.kdf, &space.id, &content).await?;
        let message = format!("Bereich {} zum Löschen markiert", space.id);
        match store.write(&path, &serialize_space_file(&file), Some(&current.sha), &message).await {
            Ok(sha) => return store.remove(&path, &sha, &format!("Bereich {} gelöscht", space.id)).await,
            Err(Error::Conflict) if attempt < MAX_ATTEMPTS => {
                current =
                    load_space::<C, D>(store, crypto, space, current.revision).await?.ok_or(Error::MissingSpace)?;
            }
            Err(error) => return Err(error),
        }
    }
    unreachable!("the loop returns")
}

/// Whether the newest version in the history of a missing file was marked as
/// deleted by one of the space's people. False if it does not open with `key`.
pub async fn deleted_on_purpose<C: Crypto, D: SpaceDocument>(
    store: &impl DataStore,
    crypto: &C,
    space: &Space<C::Key>,
) -> Result<bool, Error> {
    let path = space_path(&space.id);
    for commit in store.history(&path, 1).await? {
        // The commit that removed the file has no version of it.
        let Some(text) = store.read_at(&path, &commit.sha).await? else { continue };
        let Ok(file) = parse_space_file::<D>(&text, &space.id) else { return Ok(false) };
        return Ok(decrypt_space::<C, D>(crypto, &space.key, &file).await.is_ok_and(|c| c.deleted));
    }
    Ok(false)
}

/// An older version of the document, from the repository's history.
pub async fn load_version<C: Crypto, D: SpaceDocument>(
    store: &impl DataStore,
    crypto: &C,
    space: &Space<C::Key>,
    commit_sha: &str,
) -> Result<Option<SpaceContent<D>>, Error> {
    let Some(text) = store.read_at(&space_path(&space.id), commit_sha).await? else { return Ok(None) };
    let file = parse_space_file::<D>(&text, &space.id)?;
    decrypt_space(crypto, &space.key, &file).await.map(Some)
}

// A new key: whoever had the old one (someone who left or was removed)
// cannot open the space any more. Those who stay get the new one as an
// invitation (see `crate::invites`). Older versions in the history stay
// encrypted with the old key.

/// How the commit of a new key ends (see [`rekeyed_by`]).
pub const REKEY_TITLE: &str = "mit neuem Schlüssel";

/// Whether one of the newest versions of the space was a new key, and who
/// made it (as the commit message says; empty if it does not). The commit
/// message is no proof, but tells a device whose key stopped working what most
/// likely happened.
pub async fn rekeyed_by(store: &impl DataStore, space_id: &str) -> Result<Option<String>, Error> {
    let commits = store.history(&space_path(space_id), 1).await?;
    Ok(commits.into_iter().find(|c| c.title.ends_with(REKEY_TITLE)).map(|c| c.author))
}

/// Encrypts the space anew with `key` (named by the salt in `kdf`), on top of
/// `base`; `members` and `invited` are those who get it. `Error::Conflict` if someone
/// saved meanwhile: load the newest version and try again.
#[allow(clippy::too_many_arguments)]
pub async fn rekey_space<C: Crypto, D: SpaceDocument>(
    store: &impl DataStore,
    crypto: &C,
    space: &Space<C::Key>,
    base: &Synced<D>,
    key: C::Key,
    kdf: &KdfParams,
    members: Vec<Member>,
    invited: Vec<Invited>,
    now: &str,
) -> Result<(Space<C::Key>, Synced<D>), Error> {
    let content = SpaceContent {
        document: base.document.clone(),
        name: base.name.clone(),
        saved_at: now.to_owned(),
        revision: base.revision + 1,
        deleted: false,
        members,
        invited,
        saved_by: String::new(),
    };
    let next = Space { id: space.id.clone(), key };
    let file = encrypt_space(crypto, &next.key, kdf, &space.id, &content).await?;
    let message = format!("Bereich {} {REKEY_TITLE}", space.id);
    let sha = store.write(&space_path(&space.id), &serialize_space_file(&file), Some(&base.sha), &message).await?;
    let synced = Synced {
        document: content.document,
        name: content.name,
        sha,
        saved_at: content.saved_at,
        kdf: kdf.clone(),
        revision: content.revision,
        has_plain_name: false,
        members: content.members,
        invited: content.invited,
        saved_by: content.saved_by,
    };
    Ok((next, synced))
}

// Repair: bring back the newest genuine version after the file was deleted, damaged or reset.

/// How many versions of the history are looked at when repairing.
const MAX_REPAIR_VERSIONS: usize = 200;
/// Every distinct set of key parameters costs a slow key derivation; a forged history must not make that endless.
const MAX_KEY_DERIVATIONS: usize = 3;

#[derive(Clone, Debug)]
pub struct Restorable<K> {
    /// The file exactly as it was stored: written back unchanged.
    pub text: String,
    pub space: Space<K>,
    pub kdf: KdfParams,
    pub revision: u64,
    pub saved_at: String,
}

/// Searches the history for the version with the highest revision that opens
/// with the space's key (and was not marked as deleted, so this also undoes [`delete_space`]). Old versions written back by someone else have a
/// lower revision, files they made up do not open at all. `key_for` gives the
/// key for a file's parameters: the device's stored key, or one derived from
/// the passphrase; None if it has none for them.
pub async fn find_restorable<C: Crypto, D: SpaceDocument, F, Fut>(
    store: &impl DataStore,
    crypto: &C,
    space_id: &str,
    key_for: F,
) -> Result<Option<Restorable<C::Key>>, Error>
where
    F: Fn(KdfParams) -> Fut,
    Fut: Future<Output = Result<Option<C::Key>, Error>>,
{
    let path = space_path(space_id);
    let mut keys: Vec<(String, Option<C::Key>)> = Vec::new();
    let mut best: Option<Restorable<C::Key>> = None;
    let mut seen = 0;
    let mut page = 1;
    'pages: while seen < MAX_REPAIR_VERSIONS {
        let commits = store.history(&path, page).await?;
        if commits.is_empty() {
            break;
        }
        page += 1;
        for commit in commits {
            seen += 1;
            if seen > MAX_REPAIR_VERSIONS {
                break 'pages;
            }
            let Some(text) = store.read_at(&path, &commit.sha).await? else { continue };
            let Ok(file) = parse_space_file::<D>(&text, space_id) else { continue };
            let kdf_id = format!("{}:{}", file.kdf.iterations, file.kdf.salt);
            let key = match keys.iter().find(|(id, _)| *id == kdf_id) {
                Some((_, key)) => key.clone(),
                None if keys.len() >= MAX_KEY_DERIVATIONS => continue,
                None => {
                    let key = key_for(file.kdf.clone()).await?;
                    keys.push((kdf_id, key.clone()));
                    key
                }
            };
            let Some(key) = key else { continue };
            match decrypt_space::<C, D>(crypto, &key, &file).await {
                Ok(content) if content.deleted => {}
                Ok(content) => {
                    if best.as_ref().is_none_or(|b| content.revision > b.revision) {
                        best = Some(Restorable {
                            text,
                            space: Space { id: space_id.to_owned(), key },
                            kdf: file.kdf,
                            revision: content.revision,
                            saved_at: content.saved_at,
                        });
                    }
                }
                // Not a genuine version of this space: keep looking.
                Err(Error::Decryption | Error::InvalidSpaceFile(_)) => {}
                Err(error) => return Err(error),
            }
        }
    }
    Ok(best)
}

/// Writes a version found by [`find_restorable`] back as the current file.
pub async fn restore_space<C: Crypto, D: SpaceDocument>(
    store: &impl DataStore,
    crypto: &C,
    restorable: &Restorable<C::Key>,
    current_sha: Option<&str>,
) -> Result<Synced<D>, Error> {
    let id = &restorable.space.id;
    let message = format!("Bereich {id} wiederhergestellt");
    let sha = store.write(&space_path(id), &restorable.text, current_sha, &message).await?;
    let file = parse_space_file::<D>(&restorable.text, id)?;
    open_space_file(crypto, &restorable.space, &file, &sha, 0).await
}

// Finding spaces again: a person who lost their device (or link) knows the
// passphrase. Names are encrypted, so the only way is to try it on every space.

/// A space that opens with the passphrase given to [`find_by_passphrase`].
#[derive(Clone, Debug)]
pub struct Found<K> {
    pub space: Space<K>,
    pub kdf: KdfParams,
    /// Empty for files from before names were kept in them.
    pub name: String,
}

/// The ids of all spaces of this app in the repository.
pub async fn list_spaces(store: &impl DataStore) -> Result<Vec<String>, Error> {
    let entries = store.list(SPACES_DIR).await?;
    Ok(entries
        .into_iter()
        .filter(|e| e.kind == crate::store::EntryType::File)
        .filter_map(|e| e.name.strip_suffix(".json").map(str::to_owned))
        .filter(|id| is_hex_id(id))
        .collect())
}

/// Tries the passphrase on every space of this app, except those in `skip`
/// (already on this device). Each file has its own salt, so this costs one
/// key derivation per space.
pub async fn find_by_passphrase<C: Crypto, D: SpaceDocument>(
    store: &impl DataStore,
    crypto: &C,
    passphrase: &str,
    skip: &[String],
) -> Result<Vec<Found<C::Key>>, Error> {
    let mut found = Vec::new();
    for id in list_spaces(store).await? {
        if skip.contains(&id) {
            continue;
        }
        // Files of other apps or damaged ones simply do not match.
        let Ok(Some((file, _))) = read_space_file::<D>(store, &id).await else { continue };
        // A random key opens with no passphrase.
        if file.kdf.random {
            continue;
        }
        let key = crypto.derive_key(passphrase, &file.kdf).await?;
        if let Ok(content) = decrypt_space::<C, D>(crypto, &key, &file).await {
            found.push(Found { space: Space { id, key }, kdf: file.kdf, name: content.name });
        }
    }
    Ok(found)
}
