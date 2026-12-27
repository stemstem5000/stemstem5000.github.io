//! The file format of the local mode: one JSON file per recipe book containing
//! its versions. The file is the single source of truth; nothing is stored on a server.

use spaces_core::lang::tr;
use spaces_core::trf;
use std::collections::BTreeSet;

use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use super::Error;
pub use super::photos::Photos;
use super::photos::is_photo_data_url;
use crate::dates::is_iso_datetime;
use crate::model::RecipeBook;
use crate::validation::{Issues, ValidationIssue, check_book, deserialize, is_hex_id, js_length, validate_book};

pub const FILE_FORMAT: &str = "backen-app";
pub const EXPORT_FORMAT: &str = "backen-export";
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
    pub book: RecipeBook,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BookDocument {
    pub format: String,
    pub format_version: u32,
    pub name: String,
    /// Oldest first; the numbers keep growing (old ones are dropped beyond MAX_REVISIONS).
    pub revisions: Vec<Revision>,
    /// Only in the file: while it is open, the photos are kept in the browser and
    /// written back when the file is saved.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub photos: Option<Photos>,
}

fn invalid(path: &str, message: &str) -> Error {
    Error::InvalidDocument(vec![ValidationIssue::new(path, message)])
}

pub fn create_document(name: &str, book: RecipeBook, note: &str, now: &str) -> BookDocument {
    BookDocument {
        format: FILE_FORMAT.into(),
        format_version: FORMAT_VERSION,
        name: name.trim().to_owned(),
        revisions: vec![Revision { version: 1, saved_at: now.to_owned(), note: note.to_owned(), book }],
        photos: None,
    }
}

/// Reads file content into a document. Everything is validated; inconsistent files are rejected as a whole.
pub fn parse_document(content: &str) -> Result<BookDocument, Error> {
    let raw: Value = serde_json::from_str(content)
        .map_err(|_| invalid("", tr("Keine gültige JSON-Datei", "Not a valid JSON file")))?;
    if raw.get("format").and_then(Value::as_str) != Some(FILE_FORMAT) {
        return Err(invalid("format", tr("Keine Datei der Backrezepte", "Not a file of baking recipes")));
    }
    if raw.get("formatVersion").and_then(Value::as_f64) != Some(f64::from(FORMAT_VERSION)) {
        return Err(invalid(
            "formatVersion",
            tr("Nicht unterstützte Version des Dateiformats", "Unsupported version of the file format"),
        ));
    }
    let document: BookDocument = deserialize(raw, "").map_err(|issue| Error::InvalidDocument(vec![issue]))?;
    validate_document(document)
}

fn validate_document(mut document: BookDocument) -> Result<BookDocument, Error> {
    let mut issues = Issues::default();
    document.name = issues.text("name".into(), &document.name, tr("Name fehlt", "Name missing"), 100);
    if document.revisions.is_empty() {
        issues.add("revisions", tr("Mindestens eine Version erwartet", "At least one version expected"));
    }
    let mut previous: Option<u64> = None;
    for (index, revision) in document.revisions.iter_mut().enumerate() {
        let at = |field: &str| format!("revisions.{index}.{field}");
        if revision.version < 1 {
            issues.add(at("version"), tr("Muss positiv sein", "Must be positive"));
        }
        if let Some(p) = previous.filter(|p| revision.version <= *p) {
            issues.add(at("version"), trf!("Muss grösser als {p} sein", "Must be greater than {p}"));
        }
        previous = Some(revision.version);
        if !is_iso_datetime(&revision.saved_at) {
            issues.add(at("savedAt"), tr("Ungültiger Zeitpunkt", "Invalid time"));
        }
        if js_length(&revision.note) > 200 {
            issues.add(at("note"), tr("Höchstens 200 Zeichen", "At most 200 characters"));
        }
        revision.book = check_book(&revision.book, &at("book"), &mut issues);
    }
    for (id, value) in document.photos.iter().flatten() {
        if !is_hex_id(id) || !value.as_str().is_some_and(is_photo_data_url) {
            issues.add(format!("photos.{id}"), tr("Kein gültiges Foto", "Not a valid photo"));
        }
    }
    if issues.0.is_empty() { Ok(document) } else { Err(Error::InvalidDocument(issues.0)) }
}

/// Writes the document as pretty JSON. `photos` replaces the photos it carries
/// (e.g. by those kept in the browser); without any the key is left out.
pub fn serialize_document(document: &BookDocument, photos: Option<&Photos>) -> String {
    let mut value = serde_json::to_value(document).expect("documents serialize");
    let object = value.as_object_mut().expect("an object");
    object.remove("photos");
    if let Some(all) = photos.or(document.photos.as_ref()).filter(|p| !p.is_empty()) {
        object.insert("photos".into(), Value::Object(all.clone()));
    }
    format!("{}\n", serde_json::to_string_pretty(&value).expect("values serialize"))
}

/// Every photo a version of the document refers to: these are written into the file.
pub fn referenced_photo_ids(document: &BookDocument) -> Vec<String> {
    let mut seen = BTreeSet::new();
    let mut ids = Vec::new();
    for book in document.revisions.iter().map(|r| &r.book) {
        for id in book.recipes.iter().flat_map(|r| r.photo_ids()).cloned() {
            if seen.insert(id.clone()) {
                ids.push(id);
            }
        }
    }
    ids
}

pub fn latest_revision(document: &BookDocument) -> &Revision {
    document.revisions.last().expect("documents have at least one revision")
}

/// Appends a validated book as the next version and drops the oldest beyond MAX_REVISIONS.
pub fn append_revision(
    document: &BookDocument,
    book: &RecipeBook,
    note: &str,
    now: &str,
) -> Result<BookDocument, Error> {
    let book = validate_book(book).map_err(Error::InvalidDocument)?;
    let mut next = document.clone();
    next.revisions.push(Revision {
        version: latest_revision(document).version + 1,
        saved_at: now.to_owned(),
        note: note.trim().to_owned(),
        book,
    });
    let excess = next.revisions.len().saturating_sub(MAX_REVISIONS);
    next.revisions.drain(..excess);
    Ok(next)
}

/// Restores an older version by appending it as the newest one; nothing is lost.
pub fn restore_revision(document: &BookDocument, version: u64, now: &str) -> Result<BookDocument, Error> {
    let Some(revision) = document.revisions.iter().find(|r| r.version == version) else {
        return Err(Error::Other(trf!("Version {version} existiert nicht", "Version {version} does not exist")));
    };
    append_revision(
        document,
        &revision.book.clone(),
        &trf!("Wiederhergestellt aus Version {version}", "Restored from version {version}"),
        now,
    )
}

pub fn file_name_for(name: &str) -> String {
    let safe: String = name.chars().map(|c| if r#"\/:*?"<>|"#.contains(c) { '-' } else { c }).collect();
    format!("{safe}.json")
}

/// True if the file on disk is no longer the state that was last read or
/// written, i.e. it was changed elsewhere (e.g. on another device via a synced folder).
pub fn is_changed_elsewhere(last_known: &BookDocument, on_disk: &BookDocument) -> bool {
    let known = latest_revision(last_known);
    let disk = latest_revision(on_disk);
    known.version != disk.version || known.saved_at != disk.saved_at
}

/// A readable copy of a book with its photos («Kopie herunterladen»), from either mode.
pub fn export_book(name: &str, book: &RecipeBook, photos: &Photos, now: &str) -> String {
    let value = json!({ "format": EXPORT_FORMAT, "exportedAt": now, "name": name, "book": book, "photos": photos });
    format!("{}\n", serde_json::to_string_pretty(&value).expect("values serialize"))
}

/// A book file of the local mode, or a downloaded copy, which becomes a new local book.
pub enum OpenedBook {
    Document(BookDocument),
    /// From a copy: a new document that was not saved to a file yet.
    Copy(BookDocument),
}

pub fn read_book_file(content: &str, file_name: &str, now: &str) -> Result<OpenedBook, Error> {
    let raw: Option<Value> = serde_json::from_str(content).ok();
    if let Some(raw) = raw.filter(|r| r.get("format").and_then(Value::as_str) == Some(EXPORT_FORMAT)) {
        let book = crate::validation::validate_book_value(raw.get("book").cloned().unwrap_or(Value::Null))
            .map_err(Error::InvalidDocument)?;
        let name =
            raw.get("name").and_then(Value::as_str).filter(|n| !n.trim().is_empty()).map(str::to_owned).unwrap_or_else(
                || file_name.strip_suffix(".json").or(file_name.strip_suffix(".JSON")).unwrap_or(file_name).to_owned(),
            );
        let photos: Photos = raw
            .get("photos")
            .and_then(Value::as_object)
            .map(|p| {
                p.iter()
                    .filter(|(_, v)| v.as_str().is_some_and(is_photo_data_url))
                    .map(|(k, v)| (k.clone(), v.clone()))
                    .collect()
            })
            .unwrap_or_default();
        let mut document = create_document(&name, book, tr("Aus Kopie übernommen", "Taken from a copy"), now);
        document.photos = Some(photos);
        return Ok(OpenedBook::Copy(document));
    }
    parse_document(content).map(OpenedBook::Document)
}
