//! Tickets: bugs, suggestions and wishes about the apps, one file each in the
//! data repository (`tickets/<id>.json`). The hub shows them to everyone who
//! is signed in.
//!
//! Everyone with a token can read the whole repository, so a private ticket
//! is encrypted, title and author included. Its random key is in the file
//! once for each admin (ECDH P-256 with the admin's public key) and once for
//! the author (encrypted with the author's account key), who can so follow
//! the answers.
//!
//! An admin's key pair is in `tickets/admins/<username>.json`: the public half
//! readable, the private half encrypted with the admin's account key, which
//! stays the same through a new password. The admin's device makes it once.
//! Someone with a token could put a key of their own there; the encryption of
//! the private half is bound to the public one, so the admin's device notices
//! and brings the real one back from the history, and the other devices
//! remember which key they have seen.
//!
//! Who may change or remove what is only decided by the views: like for the
//! rest of the repository, a token can write any file.

use futures_util::future::join_all;
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::Error;
use crate::account::{ADMINS, Wrapped};
use crate::crypto::{Crypto, PublicJwk, decrypt_text, encrypt_text, new_random_key};
use crate::encoding::{base64_to_bytes, bytes_to_base64};
use crate::store::{DataStore, EntryType};
use crate::validation::is_hex_id;

pub const TICKETS_DIR: &str = "tickets";
const ADMIN_KEYS_DIR: &str = "tickets/admins";
const TICKET_FORMAT: &str = "spaces-ticket";
const ADMIN_KEY_FORMAT: &str = "spaces-ticket-admin";
const FORMAT_VERSION: u32 = 1;

pub const MAX_TITLE: usize = 120;
pub const MAX_TEXT: usize = 5000;

/// How many tickets are read at the same time.
const PARALLEL_READS: usize = 8;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Kind {
    Bug,
    Idea,
    Feature,
    App,
}

impl Kind {
    pub const ALL: [Self; 4] = [Self::Bug, Self::Idea, Self::Feature, Self::App];

    pub fn label(self) -> &'static str {
        match self {
            Self::Bug => "Fehler",
            Self::Idea => "Anregung",
            Self::Feature => "Neue Funktion",
            Self::App => "Neue App",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Status {
    Open,
    Planned,
    Done,
    Declined,
}

impl Status {
    pub const ALL: [Self; 4] = [Self::Open, Self::Planned, Self::Done, Self::Declined];

    pub fn label(self) -> &'static str {
        match self {
            Self::Open => "Offen",
            Self::Planned => "Geplant",
            Self::Done => "Erledigt",
            Self::Declined => "Abgelehnt",
        }
    }

    pub fn is_closed(self) -> bool {
        matches!(self, Self::Done | Self::Declined)
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Comment {
    pub author: String,
    /// ISO 8601
    pub created_at: String,
    pub text: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Ticket {
    pub kind: Kind,
    /// The app it is about; empty for a new app.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub app: String,
    pub title: String,
    #[serde(default)]
    pub text: String,
    /// Username, as the author's device gives it.
    pub author: String,
    /// ISO 8601
    pub created_at: String,
    pub status: Status,
    #[serde(default)]
    pub comments: Vec<Comment>,
}

/// A ticket this person may read.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Listed {
    pub id: String,
    pub private: bool,
    pub ticket: Ticket,
}

/// The tickets a person may read, and how many files could not be opened.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Tickets {
    /// Newest first.
    pub tickets: Vec<Listed>,
    /// Damaged files, and private tickets of others (or with a lost key).
    pub unreadable: usize,
}

/// Who reads and writes tickets.
pub struct Viewer<K> {
    pub username: String,
    /// The key of the person's account.
    pub key: K,
    /// Only for admins (see [`open_admin_key`]).
    pub admin: Option<AdminKey>,
}

/// An admin's key pair, opened.
#[derive(Clone, Debug, PartialEq)]
pub struct AdminKey {
    pub username: String,
    pub public: PublicJwk,
    private: Value,
}

/// An admin private tickets are encrypted for.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Recipient {
    pub username: String,
    pub key: PublicJwk,
}

#[derive(Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct TicketFile {
    format: String,
    format_version: u32,
    /// Exactly one of `ticket` (for everyone) and `sealed` (private).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    ticket: Option<Ticket>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    sealed: Option<Sealed>,
}

#[derive(Clone, Serialize, Deserialize)]
struct Sealed {
    admins: Vec<AdminCopy>,
    /// The ticket's key, encrypted with the author's account key.
    author: Wrapped,
    iv: String,
    data: String,
}

/// The ticket's key for one admin.
#[derive(Clone, Serialize, Deserialize)]
struct AdminCopy {
    admin: String,
    /// The public half of a key pair made only for this copy.
    ephemeral: PublicJwk,
    #[serde(flatten)]
    key: Wrapped,
}

#[derive(Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct AdminKeyFile {
    format: String,
    format_version: u32,
    public: PublicJwk,
    /// The private key as JWK, encrypted with the admin's account key.
    private: Wrapped,
}

fn ticket_path(id: &str) -> String {
    format!("{TICKETS_DIR}/{id}.json")
}

fn admin_key_path(username: &str) -> String {
    format!("{ADMIN_KEYS_DIR}/{username}.json")
}

fn to_text(file: &impl Serialize) -> String {
    format!("{}\n", serde_json::to_string_pretty(file).expect("files serialize"))
}

// What each ciphertext is bound to.

fn content_context(id: &str) -> String {
    format!("{TICKET_FORMAT}:v{FORMAT_VERSION}:{id}")
}

fn author_context(id: &str) -> String {
    format!("{TICKET_FORMAT}:v{FORMAT_VERSION}:{id}:author")
}

fn admin_context(id: &str, ephemeral: &PublicJwk, admin: &PublicJwk) -> String {
    format!("{TICKET_FORMAT}:v{FORMAT_VERSION}:{id}:admin:{}:{}", ephemeral.key_id(), admin.key_id())
}

fn admin_key_context(username: &str, public: &PublicJwk) -> String {
    format!("{ADMIN_KEY_FORMAT}:v{FORMAT_VERSION}:{username}:{}", public.key_id())
}

// The admins' keys

async fn read_admin_key_file<C: Crypto>(crypto: &C, username: &str, key: &C::Key, text: &str) -> Option<AdminKey> {
    let file = parse_admin_key(text)?;
    let context = admin_key_context(username, &file.public);
    let private = decrypt_text(crypto, key, &file.private.iv, &file.private.data, &context).await.ok()?;
    let private: Value = serde_json::from_str(&private).ok()?;
    Some(AdminKey { username: username.to_owned(), public: file.public, private })
}

fn parse_admin_key(text: &str) -> Option<AdminKeyFile> {
    let file: AdminKeyFile = serde_json::from_str(text).ok()?;
    (file.format == ADMIN_KEY_FORMAT && file.format_version == FORMAT_VERSION && file.public.is_valid()).then_some(file)
}

/// The admin's key pair; `key` is the key of their account. If the file is
/// gone or was changed, the newest version that `key` opens comes back from
/// the history. Only if there is none, a new pair is made.
pub async fn open_admin_key<C: Crypto>(
    store: &impl DataStore,
    crypto: &C,
    username: &str,
    key: &C::Key,
) -> Result<AdminKey, Error> {
    let path = admin_key_path(username);
    // Again after a conflict: another device of the admin was faster.
    for _ in 0..3 {
        let current = store.read(&path).await?;
        if let Some(file) = &current
            && let Some(found) = read_admin_key_file(crypto, username, key, &file.text).await
        {
            return Ok(found);
        }
        let sha = current.as_ref().map(|f| f.sha.as_str());
        let mut restored = None;
        for commit in store.history(&path, 1).await? {
            // At a commit that removed the file there is nothing to read.
            let Some(text) = store.read_at(&path, &commit.sha).await? else { continue };
            if let Some(found) = read_admin_key_file(crypto, username, key, &text).await {
                restored = Some((found, text));
                break;
            }
        }
        let (admin, text, message) = match restored {
            Some((admin, text)) => (admin, text, format!("Ticket-Schlüssel von {username} wiederhergestellt")),
            None => {
                let (private, public) = crypto.generate_agreement_key().await?;
                let context = admin_key_context(username, &public);
                let sealed = encrypt_text(crypto, key, &private.to_string(), &context).await?;
                let file = AdminKeyFile {
                    format: ADMIN_KEY_FORMAT.into(),
                    format_version: FORMAT_VERSION,
                    public: public.clone(),
                    private: Wrapped { iv: sealed.iv, data: sealed.data },
                };
                let admin = AdminKey { username: username.to_owned(), public, private };
                (admin, to_text(&file), format!("Ticket-Schlüssel von {username} angelegt"))
            }
        };
        match store.write(&path, &text, sha, &message).await {
            Ok(_) => return Ok(admin),
            Err(Error::Conflict) => continue,
            Err(error) => return Err(error),
        }
    }
    Err(Error::Conflict)
}

/// The admins private tickets go to. Empty until an admin has opened the hub.
pub async fn recipients(store: &impl DataStore) -> Result<Vec<Recipient>, Error> {
    let mut found = Vec::new();
    for username in ADMINS {
        let Some(file) = store.read(&admin_key_path(username)).await? else { continue };
        if let Some(file) = parse_admin_key(&file.text) {
            found.push(Recipient { username: username.to_owned(), key: file.public });
        }
    }
    Ok(found)
}

// Private tickets

/// The key both ends reach: from the ephemeral private and the admin's public
/// key, or the other way round.
async fn shared_key<C: Crypto>(crypto: &C, private: &Value, public: &PublicJwk, context: &str) -> Result<C::Key, Error> {
    let mut input = format!("{context}:").into_bytes();
    input.extend(crypto.agree(private, public).await?);
    crypto.import_key(&crypto.sha256(&input).await?).await
}

async fn wrap<C: Crypto>(crypto: &C, key: &C::Key, raw: &[u8], context: &str) -> Result<Wrapped, Error> {
    let encrypted = encrypt_text(crypto, key, &bytes_to_base64(raw), context).await?;
    Ok(Wrapped { iv: encrypted.iv, data: encrypted.data })
}

async fn unwrap<C: Crypto>(crypto: &C, key: &C::Key, wrapped: &Wrapped, context: &str) -> Result<C::Key, Error> {
    let raw = decrypt_text(crypto, key, &wrapped.iv, &wrapped.data, context).await?;
    crypto.import_key(&base64_to_bytes(&raw).ok_or(Error::Decryption)?).await
}

async fn seal<C: Crypto>(
    crypto: &C,
    author_key: &C::Key,
    recipients: &[Recipient],
    id: &str,
    ticket: &Ticket,
) -> Result<Sealed, Error> {
    let (raw, key) = new_random_key(crypto).await?;
    let mut admins = Vec::new();
    for recipient in recipients {
        let (private, ephemeral) = crypto.generate_agreement_key().await?;
        let context = admin_context(id, &ephemeral, &recipient.key);
        let shared = shared_key(crypto, &private, &recipient.key, &context).await?;
        let key = wrap(crypto, &shared, &raw, &context).await?;
        admins.push(AdminCopy { admin: recipient.username.clone(), ephemeral, key });
    }
    let author = wrap(crypto, author_key, &raw, &author_context(id)).await?;
    let content = encrypt_text(crypto, &key, &content_text(ticket), &content_context(id)).await?;
    Ok(Sealed { admins, author, iv: content.iv, data: content.data })
}

fn content_text(ticket: &Ticket) -> String {
    serde_json::to_string(ticket).expect("tickets serialize")
}

/// The key of a private ticket, if it is for this person.
async fn ticket_key<C: Crypto>(crypto: &C, viewer: &Viewer<C::Key>, id: &str, sealed: &Sealed) -> Result<C::Key, Error> {
    if let Some(admin) = &viewer.admin {
        for copy in sealed.admins.iter().filter(|c| c.admin == admin.username && c.ephemeral.is_valid()) {
            let context = admin_context(id, &copy.ephemeral, &admin.public);
            let Ok(shared) = shared_key(crypto, &admin.private, &copy.ephemeral, &context).await else { continue };
            if let Ok(key) = unwrap(crypto, &shared, &copy.key, &context).await {
                return Ok(key);
            }
        }
    }
    unwrap(crypto, &viewer.key, &sealed.author, &author_context(id)).await
}

// Reading and writing

fn damaged() -> Error {
    Error::InvalidContent("Das Ticket ist beschädigt.".into())
}

fn parse_file(text: &str) -> Result<TicketFile, Error> {
    let file: TicketFile = serde_json::from_str(text).map_err(|_| damaged())?;
    let valid = file.format == TICKET_FORMAT
        && file.format_version == FORMAT_VERSION
        && file.ticket.is_some() != file.sealed.is_some();
    if valid { Ok(file) } else { Err(damaged()) }
}

/// The ticket in a file, and for a private one its key.
async fn open_file<C: Crypto>(
    crypto: &C,
    viewer: &Viewer<C::Key>,
    id: &str,
    file: &TicketFile,
) -> Result<(Ticket, Option<C::Key>), Error> {
    if let Some(ticket) = &file.ticket {
        return Ok((ticket.clone(), None));
    }
    let sealed = file.sealed.as_ref().ok_or_else(damaged)?;
    let key = ticket_key(crypto, viewer, id, sealed).await?;
    let text = decrypt_text(crypto, &key, &sealed.iv, &sealed.data, &content_context(id)).await?;
    Ok((serde_json::from_str(&text).map_err(|_| damaged())?, Some(key)))
}

/// The tickets this person may read: all public ones, their own private ones,
/// and for an admin every private one.
pub async fn list_tickets<C: Crypto>(
    store: &impl DataStore,
    crypto: &C,
    viewer: &Viewer<C::Key>,
) -> Result<Tickets, Error> {
    let ids: Vec<String> = store
        .list(TICKETS_DIR)
        .await?
        .into_iter()
        .filter(|e| e.kind == EntryType::File)
        .filter_map(|e| e.name.strip_suffix(".json").map(str::to_owned))
        .filter(|id| is_hex_id(id))
        .collect();
    let mut result = Tickets::default();
    for chunk in ids.chunks(PARALLEL_READS) {
        let read = join_all(chunk.iter().map(async |id| -> Result<Option<Listed>, Error> {
            // Removed since the list was read.
            let Some(remote) = store.read(&ticket_path(id)).await? else { return Ok(None) };
            let file = parse_file(&remote.text)?;
            let (ticket, _) = open_file(crypto, viewer, id, &file).await?;
            Ok(Some(Listed { id: id.clone(), private: file.sealed.is_some(), ticket }))
        }))
        .await;
        for ticket in read {
            match ticket {
                Ok(ticket) => result.tickets.extend(ticket),
                Err(Error::Decryption | Error::InvalidContent(_)) => result.unreadable += 1,
                Err(error) => return Err(error),
            }
        }
    }
    // ISO dates sort as text.
    result.tickets.sort_by(|a, b| b.ticket.created_at.cmp(&a.ticket.created_at));
    Ok(result)
}

fn checked_text(text: &str, max: usize, what: &str) -> Result<String, Error> {
    let text = text.trim();
    if text.chars().count() > max {
        return Err(Error::Other(format!("{what} darf höchstens {max} Zeichen haben.")));
    }
    Ok(text.to_owned())
}

/// What someone enters for a new ticket.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NewTicket {
    pub kind: Kind,
    pub app: String,
    pub title: String,
    pub text: String,
}

/// Reports a ticket: for everyone, or with `private_for` encrypted for those
/// admins and the author.
pub async fn create_ticket<C: Crypto>(
    store: &impl DataStore,
    crypto: &C,
    viewer: &Viewer<C::Key>,
    new: &NewTicket,
    private_for: Option<&[Recipient]>,
    now: &str,
) -> Result<Listed, Error> {
    let title = checked_text(&new.title, MAX_TITLE, "Der Titel")?;
    if title.is_empty() {
        return Err(Error::Other("Gib dem Ticket einen Titel.".into()));
    }
    let ticket = Ticket {
        kind: new.kind,
        app: if new.kind == Kind::App { String::new() } else { new.app.clone() },
        title,
        text: checked_text(&new.text, MAX_TEXT, "Die Beschreibung")?,
        author: viewer.username.clone(),
        created_at: now.to_owned(),
        status: Status::Open,
        comments: Vec::new(),
    };
    let id = crypto.random_hex(8);
    let sealed = match private_for {
        // Never fall back to a readable ticket.
        Some([]) => return Err(Error::Other("Privat melden geht erst, wenn ein Admin den Hub einmal geöffnet hat.".into())),
        Some(recipients) => Some(seal(crypto, &viewer.key, recipients, &id, &ticket).await?),
        None => None,
    };
    let private = sealed.is_some();
    let file = TicketFile {
        format: TICKET_FORMAT.into(),
        format_version: FORMAT_VERSION,
        ticket: (!private).then(|| ticket.clone()),
        sealed,
    };
    store.write(&ticket_path(&id), &to_text(&file), None, &format!("Ticket {id} angelegt")).await?;
    Ok(Listed { id, private, ticket })
}

/// Applies `change` to the newest version of the ticket and saves it; again
/// if someone else saved meanwhile. A private ticket stays private.
pub async fn change_ticket<C: Crypto>(
    store: &impl DataStore,
    crypto: &C,
    viewer: &Viewer<C::Key>,
    id: &str,
    change: impl Fn(&mut Ticket),
) -> Result<Listed, Error> {
    let path = ticket_path(id);
    for _ in 0..5 {
        let Some(remote) = store.read(&path).await? else {
            return Err(Error::Other("Dieses Ticket gibt es nicht mehr.".into()));
        };
        let mut file = parse_file(&remote.text)?;
        let (mut ticket, key) = open_file(crypto, viewer, id, &file).await?;
        change(&mut ticket);
        match (&mut file.sealed, &key) {
            (Some(sealed), Some(key)) => {
                let content = encrypt_text(crypto, key, &content_text(&ticket), &content_context(id)).await?;
                sealed.iv = content.iv;
                sealed.data = content.data;
            }
            _ => file.ticket = Some(ticket.clone()),
        }
        match store.write(&path, &to_text(&file), Some(&remote.sha), &format!("Ticket {id} aktualisiert")).await {
            Ok(_) => return Ok(Listed { id: id.to_owned(), private: key.is_some(), ticket }),
            Err(Error::Conflict) => continue,
            Err(error) => return Err(error),
        }
    }
    Err(Error::Conflict)
}

pub async fn add_comment<C: Crypto>(
    store: &impl DataStore,
    crypto: &C,
    viewer: &Viewer<C::Key>,
    id: &str,
    text: &str,
    now: &str,
) -> Result<Listed, Error> {
    let text = checked_text(text, MAX_TEXT, "Der Kommentar")?;
    if text.is_empty() {
        return Err(Error::Other("Der Kommentar ist leer.".into()));
    }
    let comment = Comment { author: viewer.username.clone(), created_at: now.to_owned(), text };
    change_ticket(store, crypto, viewer, id, |t| t.comments.push(comment.clone())).await
}

/// Takes the ticket out of the list. It stays in the repository's history.
pub async fn remove_ticket(store: &impl DataStore, id: &str) -> Result<(), Error> {
    let path = ticket_path(id);
    for _ in 0..3 {
        let Some(file) = store.read(&path).await? else { return Ok(()) };
        match store.remove(&path, &file.sha, &format!("Ticket {id} entfernt")).await {
            Err(Error::Conflict) => continue,
            other => return other,
        }
    }
    Err(Error::Conflict)
}
