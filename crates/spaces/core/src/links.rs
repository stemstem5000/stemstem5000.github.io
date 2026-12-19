//! Links that carry data in their fragment (never sent to any server):
//! access for a person (a token for all apps), invitations to a space, and
//! requests for access.

use serde_json::{Value, json};

use crate::dates::is_iso_date;
use crate::encoding::{from_base64_url, base64_url_to_bytes, to_base64_url, bytes_to_base64_url};
use crate::validation::{is_hex_id, js_length};

/// What a device needs to open a shared space.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DeviceAccess {
    pub space_id: String,
    /// The token of an invitation from before accounts; empty in invitations
    /// that share only the space (the device uses its own access).
    pub token: String,
}

const JOIN_PREFIX: &str = "#join=";

/// `base` is the address of the app, e.g. `https://example.org/app/`.
pub fn invite_link(access: &DeviceAccess, base: &str) -> String {
    named_invite_link(access, "", base)
}

/// An invitation that also carries the space's name, so it shows before the
/// space is unlocked. The link goes only to the person invited.
pub fn named_invite_link(access: &DeviceAccess, name: &str, base: &str) -> String {
    invite_link_with(access, name, None, base)
}

/// Like [`named_invite_link`], with the day the token expires (`YYYY-MM-DD`),
/// so the invited device can warn in time.
pub fn invite_link_with(access: &DeviceAccess, name: &str, expires: Option<&str>, base: &str) -> String {
    format!("{base}{JOIN_PREFIX}{}", to_base64_url(&invite_data(access, name, expires).to_string()))
}

/// An invitation that carries the space's key (32 bytes): whoever opens it
/// with an account of their own is in, without a passphrase. Like the key
/// itself, it belongs only in an end-to-end encrypted message.
pub fn invite_link_with_key(access: &DeviceAccess, name: &str, key: &[u8], base: &str) -> String {
    let mut data = invite_data(access, name, None);
    data["k"] = bytes_to_base64_url(key).into();
    format!("{base}{JOIN_PREFIX}{}", to_base64_url(&data.to_string()))
}

/// The space's key in an invitation, if it carries one.
pub fn invite_key(text: &str) -> Option<Vec<u8>> {
    let raw = payload(text, JOIN_PREFIX)?;
    let key = base64_url_to_bytes(raw.get("k")?.as_str()?)?;
    (key.len() == 32).then_some(key)
}

fn invite_data(access: &DeviceAccess, name: &str, expires: Option<&str>) -> Value {
    let mut data = json!({ "h": access.space_id });
    if !access.token.is_empty() {
        data["t"] = access.token.clone().into();
    }
    if !name.trim().is_empty() {
        data["n"] = name.trim().into();
    }
    if let Some(expires) = expires.filter(|e| is_iso_date(e)) {
        data["e"] = expires.into();
    }
    data
}

/// The day the token of an invitation expires, if the link says.
pub fn invite_expiry(text: &str) -> Option<String> {
    expiry_of(&payload(text, JOIN_PREFIX)?)
}

fn expiry_of(raw: &Value) -> Option<String> {
    raw.get("e")?.as_str().filter(|e| is_iso_date(e)).map(str::to_owned)
}

/// The name in an invitation, if it has one.
pub fn invite_name(text: &str) -> Option<String> {
    let raw = payload(text, JOIN_PREFIX)?;
    let name = raw.get("n")?.as_str()?.trim();
    (!name.is_empty() && js_length(name) <= 100).then(|| name.to_owned())
}

fn payload(text: &str, prefix: &str) -> Option<Value> {
    let index = text.find(prefix)?;
    let decoded = from_base64_url(text[index + prefix.len()..].trim())?;
    serde_json::from_str(&decoded).ok()
}

/// Reads a full invite link or just its fragment; None if it is not one.
pub fn parse_invite(text: &str) -> Option<DeviceAccess> {
    let raw = payload(text, JOIN_PREFIX)?;
    let space_id = raw.get("h")?.as_str()?;
    let token = raw.get("t").and_then(Value::as_str).unwrap_or_default().trim();
    is_hex_id(space_id).then(|| DeviceAccess { space_id: space_id.to_owned(), token: token.to_owned() })
}

const ACCESS_PREFIX: &str = "#access=";

/// Access for a person: the token for the data repository, valid in every
/// app that uses it. With it, the person creates spaces and invites others.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct AccessGrant {
    pub token: String,
    /// The day the token expires on GitHub (`YYYY-MM-DD`), if the admin noted it.
    pub expires: Option<String>,
    /// Whom the admin made it for; written into the history with each change.
    pub name: Option<String>,
}

pub const MAX_PERSON_NAME: usize = 60;

pub fn access_link(grant: &AccessGrant, base: &str) -> String {
    let mut data = json!({ "t": grant.token.trim() });
    if let Some(expires) = grant.expires.as_deref().filter(|e| is_iso_date(e)) {
        data["e"] = expires.into();
    }
    if let Some(name) = grant.name.as_deref().map(str::trim).filter(|n| !n.is_empty()) {
        data["n"] = name.into();
    }
    format!("{base}{ACCESS_PREFIX}{}", to_base64_url(&data.to_string()))
}

/// Reads an access link or just its fragment; None if it is none.
pub fn parse_access(text: &str) -> Option<AccessGrant> {
    let raw = payload(text, ACCESS_PREFIX)?;
    let token = raw.get("t")?.as_str()?.trim();
    let name = raw
        .get("n")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|n| !n.is_empty() && js_length(n) <= MAX_PERSON_NAME)
        .map(str::to_owned);
    (!token.is_empty()).then(|| AccessGrant { token: token.to_owned(), expires: expiry_of(&raw), name })
}

/// Whole days from `today` until the token expires (both `YYYY-MM-DD`);
/// negative once it has expired.
pub fn days_until(expires: &str, today: &str) -> Option<i64> {
    let day = |d: &str| crate::dates::iso_datetime_millis(&format!("{d}T00:00:00Z")).map(|ms| ms / 86_400_000);
    Some(day(expires)? - day(today)?)
}

/// Shown from this many days before a token expires.
pub const EXPIRY_WARNING_DAYS: i64 = 30;

/// A request for access. Whoever asks has no token yet and cannot write to
/// the data repository, so the request travels as a link the person sends to
/// the admin. It holds no secret; the admin decides.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SpaceRequest {
    /// Who is asking.
    pub name: String,
    /// A message to the admin.
    pub message: String,
}

pub const MAX_REQUEST_NAME: usize = 100;
pub const MAX_REQUEST_MESSAGE: usize = 500;

const REQUEST_PREFIX: &str = "#request=";

pub fn request_link(request: &SpaceRequest, base: &str) -> String {
    let data = json!({ "n": request.name.trim(), "m": request.message.trim() }).to_string();
    format!("{base}{REQUEST_PREFIX}{}", to_base64_url(&data))
}

/// Reads a request link or just its fragment; None if it is none.
pub fn parse_request(text: &str) -> Option<SpaceRequest> {
    let raw = payload(text, REQUEST_PREFIX)?;
    let field = |key: &str| raw.get(key).and_then(Value::as_str).unwrap_or("").trim().to_owned();
    let (name, message) = (field("n"), field("m"));
    if name.is_empty() || js_length(&name) > MAX_REQUEST_NAME || js_length(&message) > MAX_REQUEST_MESSAGE {
        return None;
    }
    Some(SpaceRequest { name, message })
}

/// Saves at most this far apart belong to the same editing session.
pub const SESSION_GAP_MS: i64 = 10 * 60_000;

/// A commit of the data repository: one save.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Commit {
    pub sha: String,
    /// ISO 8601; empty if unknown.
    pub date: String,
    /// Who saved it, as the device named its person (see [`sign_message`]); empty if unknown.
    pub author: String,
    /// The first line of the commit message, e.g. «Bereich … aktualisiert».
    pub title: String,
}

/// The first line of a commit message.
pub fn message_title(message: &str) -> String {
    message.lines().next().unwrap_or_default().trim().to_owned()
}

const AUTHOR_PREFIX: &str = "Von: ";

/// The commit message with the person's name on its last line. All tokens
/// belong to the admin's account, so git alone cannot tell who it was.
pub fn sign_message(message: &str, name: &str) -> String {
    let name: String = name.trim().chars().filter(|c| !c.is_control()).collect();
    if name.is_empty() { message.to_owned() } else { format!("{message}\n\n{AUTHOR_PREFIX}{name}") }
}

/// The name [`sign_message`] put into a commit message; empty if none.
pub fn message_author(message: &str) -> String {
    message
        .lines()
        .last()
        .and_then(|line| line.strip_prefix(AUTHOR_PREFIX))
        .map(|name| name.trim().to_owned())
        .unwrap_or_default()
}

/// Saves close together count as one editing session; its newest save stands for it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct VersionGroup {
    /// All saves of the session, newest first.
    pub commits: Vec<Commit>,
}

impl VersionGroup {
    pub fn latest(&self) -> &Commit {
        &self.commits[0]
    }
}

/// Groups commits given newest first. Commits without a date stay on their own.
pub fn group_commits(commits: &[Commit], gap_ms: i64) -> Vec<VersionGroup> {
    let mut groups: Vec<VersionGroup> = Vec::new();
    let mut previous: Option<i64> = None;
    for commit in commits {
        let time = parse_commit_date(&commit.date);
        match (groups.last_mut(), previous, time) {
            (Some(group), Some(p), Some(t)) if p - t <= gap_ms => group.commits.push(commit.clone()),
            _ => groups.push(VersionGroup { commits: vec![commit.clone()] }),
        }
        previous = time;
    }
    groups
}

/// GitHub dates look like `2026-12-13T19:15:00Z`.
fn parse_commit_date(date: &str) -> Option<i64> {
    crate::dates::iso_datetime_millis(date)
}
