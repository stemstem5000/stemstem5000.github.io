//! The file format of the local mode: one JSON file per shopping list containing
//! its versions. The file is the single source of truth; nothing is stored on a server.

use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use spaces_core::dates::is_iso_datetime;

use super::Error;
use crate::model::ShoppingList;
use crate::validation::{Issues, ValidationIssue, check_list, deserialize, js_length, validate_list};

pub const FILE_FORMAT: &str = "einkaufen-app";
pub const EXPORT_FORMAT: &str = "einkaufen-export";
pub const FORMAT_VERSION: u32 = 1;
/// How many versions a file keeps; older ones are dropped when a new one is saved.
pub const MAX_REVISIONS: usize = 30;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Revision {
    pub version: u64,
    /// ISO 8601 timestamp in UTC, e.g. `2026-11-28T10:00:00.000Z`.
    pub saved_at: String,
    pub note: String,
    pub list: ShoppingList,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ListDocument {
    pub format: String,
    pub format_version: u32,
    pub name: String,
    /// Oldest first; the numbers keep growing (old ones are dropped beyond MAX_REVISIONS).
    pub revisions: Vec<Revision>,
}

fn invalid(path: &str, message: &str) -> Error {
    Error::InvalidDocument(vec![ValidationIssue::new(path, message)])
}

pub fn create_document(name: &str, list: ShoppingList, note: &str, now: &str) -> ListDocument {
    ListDocument {
        format: FILE_FORMAT.into(),
        format_version: FORMAT_VERSION,
        name: name.trim().to_owned(),
        revisions: vec![Revision { version: 1, saved_at: now.to_owned(), note: note.to_owned(), list }],
    }
}

/// Reads file content into a document. Everything is validated; inconsistent files are rejected as a whole.
pub fn parse_document(content: &str) -> Result<ListDocument, Error> {
    let raw: Value = serde_json::from_str(content).map_err(|_| invalid("", "Keine gültige JSON-Datei"))?;
    if raw.get("format").and_then(Value::as_str) != Some(FILE_FORMAT) {
        return Err(invalid("format", "Keine Datei der Einkaufsliste"));
    }
    if raw.get("formatVersion").and_then(Value::as_f64) != Some(f64::from(FORMAT_VERSION)) {
        return Err(invalid("formatVersion", "Nicht unterstützte Version des Dateiformats"));
    }
    let document: ListDocument = deserialize(raw, "").map_err(|issue| Error::InvalidDocument(vec![issue]))?;
    validate_document(document)
}

fn validate_document(mut document: ListDocument) -> Result<ListDocument, Error> {
    let mut issues = Issues::default();
    document.name = issues.text("name".into(), &document.name, "Name fehlt", 100);
    if document.revisions.is_empty() {
        issues.add("revisions", "Mindestens eine Version erwartet");
    }
    let mut previous: Option<u64> = None;
    for (index, revision) in document.revisions.iter_mut().enumerate() {
        let at = |field: &str| format!("revisions.{index}.{field}");
        if revision.version < 1 {
            issues.add(at("version"), "Muss positiv sein");
        }
        if let Some(p) = previous.filter(|p| revision.version <= *p) {
            issues.add(at("version"), format!("Muss grösser als {p} sein"));
        }
        previous = Some(revision.version);
        if !is_iso_datetime(&revision.saved_at) {
            issues.add(at("savedAt"), "Ungültiger Zeitpunkt");
        }
        if js_length(&revision.note) > 200 {
            issues.add(at("note"), "Höchstens 200 Zeichen");
        }
        revision.list = check_list(&revision.list, &at("list"), &mut issues);
    }
    if issues.0.is_empty() { Ok(document) } else { Err(Error::InvalidDocument(issues.0)) }
}

/// Writes the document as pretty JSON.
pub fn serialize_document(document: &ListDocument) -> String {
    format!("{}\n", serde_json::to_string_pretty(document).expect("documents serialize"))
}

pub fn latest_revision(document: &ListDocument) -> &Revision {
    document.revisions.last().expect("documents have at least one revision")
}

/// Appends a validated list as the next version and drops the oldest beyond MAX_REVISIONS.
pub fn append_revision(
    document: &ListDocument,
    list: &ShoppingList,
    note: &str,
    now: &str,
) -> Result<ListDocument, Error> {
    let list = validate_list(list).map_err(Error::InvalidDocument)?;
    let mut next = document.clone();
    next.revisions.push(Revision {
        version: latest_revision(document).version + 1,
        saved_at: now.to_owned(),
        note: note.trim().to_owned(),
        list,
    });
    let excess = next.revisions.len().saturating_sub(MAX_REVISIONS);
    next.revisions.drain(..excess);
    Ok(next)
}

/// Restores an older version by appending it as the newest one; nothing is lost.
pub fn restore_revision(document: &ListDocument, version: u64, now: &str) -> Result<ListDocument, Error> {
    let Some(revision) = document.revisions.iter().find(|r| r.version == version) else {
        return Err(Error::Other(format!("Version {version} existiert nicht")));
    };
    append_revision(document, &revision.list.clone(), &format!("Wiederhergestellt aus Version {version}"), now)
}

pub fn file_name_for(name: &str) -> String {
    let safe: String = name.chars().map(|c| if r#"\/:*?"<>|"#.contains(c) { '-' } else { c }).collect();
    format!("{safe}.json")
}

/// True if the file on disk is no longer the state that was last read or
/// written, i.e. it was changed elsewhere (e.g. on another device via a synced folder).
pub fn is_changed_elsewhere(last_known: &ListDocument, on_disk: &ListDocument) -> bool {
    let known = latest_revision(last_known);
    let disk = latest_revision(on_disk);
    known.version != disk.version || known.saved_at != disk.saved_at
}

/// A readable copy of a list («Kopie herunterladen»), from either mode.
pub fn export_list(name: &str, list: &ShoppingList, now: &str) -> String {
    let value = json!({ "format": EXPORT_FORMAT, "exportedAt": now, "name": name, "list": list });
    format!("{}\n", serde_json::to_string_pretty(&value).expect("values serialize"))
}

/// A list file of the local mode, or a downloaded copy, which becomes a new local list.
pub enum OpenedList {
    Document(ListDocument),
    /// From a copy: a new document that was not saved to a file yet.
    Copy(ListDocument),
}

pub fn read_list_file(content: &str, file_name: &str, now: &str) -> Result<OpenedList, Error> {
    let raw: Option<Value> = serde_json::from_str(content).ok();
    if let Some(raw) = raw.filter(|r| r.get("format").and_then(Value::as_str) == Some(EXPORT_FORMAT)) {
        let list = crate::validation::validate_list_value(raw.get("list").cloned().unwrap_or(Value::Null))
            .map_err(Error::InvalidDocument)?;
        let name =
            raw.get("name").and_then(Value::as_str).filter(|n| !n.trim().is_empty()).map(str::to_owned).unwrap_or_else(
                || file_name.strip_suffix(".json").or(file_name.strip_suffix(".JSON")).unwrap_or(file_name).to_owned(),
            );
        let document = create_document(&name, list, "Aus Kopie übernommen", now);
        return Ok(OpenedList::Copy(document));
    }
    parse_document(content).map(OpenedList::Document)
}
