//! Links that carry data in their fragment (never sent to any server):
//! invitations with household and token, and requests for a household.

use serde_json::{Value, json};

use crate::storage::encoding::{from_base64_url, to_base64_url};
use crate::validation::{is_hex_id, js_length};

/// What a device needs to open a shared household.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DeviceAccess {
    pub household_id: String,
    pub token: String,
}

const JOIN_PREFIX: &str = "#join=";

/// `base` is the address of the app, e.g. `https://example.org/app/`.
pub fn invite_link(access: &DeviceAccess, base: &str) -> String {
    let data = json!({ "h": access.household_id, "t": access.token }).to_string();
    format!("{base}{JOIN_PREFIX}{}", to_base64_url(&data))
}

fn payload(text: &str, prefix: &str) -> Option<Value> {
    let index = text.find(prefix)?;
    let decoded = from_base64_url(text[index + prefix.len()..].trim())?;
    serde_json::from_str(&decoded).ok()
}

/// Reads a full invite link or just its fragment; None if it is not one.
pub fn parse_invite(text: &str) -> Option<DeviceAccess> {
    let raw = payload(text, JOIN_PREFIX)?;
    let household_id = raw.get("h")?.as_str()?;
    let token = raw.get("t")?.as_str()?;
    (is_hex_id(household_id) && !token.is_empty())
        .then(|| DeviceAccess { household_id: household_id.to_owned(), token: token.to_owned() })
}

/// A request to join the shared plan. A new household has no token yet and
/// cannot write to the data repository, so the request travels as a link the
/// person sends to the admin. It holds no secret; the admin decides.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct HouseholdRequest {
    /// Becomes the household's name in the registry.
    pub name: String,
    /// Who is asking, so the admin knows them.
    pub message: String,
}

pub const MAX_REQUEST_NAME: usize = 100;
pub const MAX_REQUEST_MESSAGE: usize = 500;

const REQUEST_PREFIX: &str = "#request=";

pub fn request_link(request: &HouseholdRequest, base: &str) -> String {
    let data = json!({ "n": request.name.trim(), "m": request.message.trim() }).to_string();
    format!("{base}{REQUEST_PREFIX}{}", to_base64_url(&data))
}

/// Reads a request link or just its fragment; None if it is none.
pub fn parse_request(text: &str) -> Option<HouseholdRequest> {
    let raw = payload(text, REQUEST_PREFIX)?;
    let field = |key: &str| raw.get(key).and_then(Value::as_str).unwrap_or("").trim().to_owned();
    let (name, message) = (field("n"), field("m"));
    if name.is_empty() || js_length(&name) > MAX_REQUEST_NAME || js_length(&message) > MAX_REQUEST_MESSAGE {
        return None;
    }
    Some(HouseholdRequest { name, message })
}

/// Saves at most this far apart belong to the same editing session.
pub const SESSION_GAP_MS: i64 = 10 * 60_000;

/// A commit of the data repository: one save.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Commit {
    pub sha: String,
    /// ISO 8601; empty if unknown.
    pub date: String,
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
