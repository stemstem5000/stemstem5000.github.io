//! The file format: one JSON file per budget containing the full revision
//! history. The file is the single source of truth; the website itself
//! stores nothing on a server.
//!
//! Files are compatible with the TypeScript version of the app.

use std::fmt;

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::budget::Budget;
use crate::validation::{Issues, ValidationIssue, check_budget, deserialize, validate_budget};

pub const FILE_FORMAT: &str = "budget-app";
pub const FORMAT_VERSION: u32 = 1;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Revision {
    pub version: u32,
    /// ISO 8601 timestamp in UTC, e.g. `2026-11-28T10:00:00.000Z`.
    pub saved_at: String,
    pub note: String,
    pub budget: Budget,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BudgetDocument {
    pub format: String,
    pub format_version: u32,
    pub name: String,
    /// Oldest first; versions are 1, 2, 3, … without gaps.
    pub revisions: Vec<Revision>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct InvalidDocument {
    pub issues: Vec<ValidationIssue>,
}

impl fmt::Display for InvalidDocument {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let issues: Vec<String> = self
            .issues
            .iter()
            .map(|i| format!("{}: {}", if i.path.is_empty() { "(Datei)" } else { &i.path }, i.message))
            .collect();
        write!(f, "Ungültige Datei: {}", issues.join("; "))
    }
}

impl std::error::Error for InvalidDocument {}

impl From<Vec<ValidationIssue>> for InvalidDocument {
    fn from(issues: Vec<ValidationIssue>) -> Self {
        Self { issues }
    }
}

pub fn create_document(name: &str, budget: Budget, note: &str, now: &str) -> BudgetDocument {
    BudgetDocument {
        format: FILE_FORMAT.to_owned(),
        format_version: FORMAT_VERSION,
        name: name.trim().to_owned(),
        revisions: vec![Revision { version: 1, saved_at: now.to_owned(), note: note.to_owned(), budget }],
    }
}

/// Reads file content into a document. Everything is validated; inconsistent files are rejected as a whole.
pub fn parse_document(content: &str) -> Result<BudgetDocument, InvalidDocument> {
    let raw: Value = serde_json::from_str(content)
        .map_err(|_| InvalidDocument::from(vec![ValidationIssue::new("", "Keine gültige JSON-Datei")]))?;
    if raw.get("format").and_then(Value::as_str) != Some(FILE_FORMAT) {
        return Err(vec![ValidationIssue::new("format", "Keine Budget-Datei")].into());
    }
    if raw.get("formatVersion").and_then(Value::as_f64) != Some(f64::from(FORMAT_VERSION)) {
        return Err(vec![ValidationIssue::new("formatVersion", "Nicht unterstützte Version des Dateiformats")].into());
    }
    let document: BudgetDocument = deserialize(raw, "").map_err(|issue| vec![issue])?;
    validate_document(document)
}

fn validate_document(mut document: BudgetDocument) -> Result<BudgetDocument, InvalidDocument> {
    let mut issues = Issues::default();
    document.name = issues.text("name", &document.name, "Name fehlt", 100);
    if document.revisions.is_empty() {
        issues.add("revisions", "Mindestens eine Version erwartet");
    }
    for (index, revision) in document.revisions.iter_mut().enumerate() {
        let at = |field: &str| format!("revisions.{index}.{field}");
        if !is_iso_datetime(&revision.saved_at) {
            issues.add(at("savedAt"), "Ungültiger Zeitpunkt");
        }
        if revision.note.chars().count() > 200 {
            issues.add(at("note"), "Höchstens 200 Zeichen");
        }
        revision.budget = check_budget(&revision.budget, &at("budget"), &mut issues);
        let expected = index as u32 + 1;
        if revision.version != expected {
            issues.add(at("version"), format!("Version {expected} erwartet"));
        }
    }
    if issues.0.is_empty() { Ok(document) } else { Err(issues.0.into()) }
}

/// `YYYY-MM-DDTHH:MM[:SS[.fff…]]Z`, as written by `Date.toISOString()`.
fn is_iso_datetime(text: &str) -> bool {
    let bytes = text.as_bytes();
    let digits = |range: std::ops::Range<usize>| bytes.get(range).is_some_and(|d| d.iter().all(u8::is_ascii_digit));
    let at = |i: usize, c: u8| bytes.get(i) == Some(&c);
    if !(digits(0..4) && at(4, b'-') && digits(5..7) && at(7, b'-') && digits(8..10) && at(10, b'T'))
        || !(digits(11..13) && at(13, b':') && digits(14..16))
    {
        return false;
    }
    let number = |range: std::ops::Range<usize>| text[range].parse::<u32>().unwrap_or(99);
    if !(1..=12).contains(&number(5..7))
        || !(1..=31).contains(&number(8..10))
        || number(11..13) > 23
        || number(14..16) > 59
    {
        return false;
    }
    let Some(rest) = text[16..].strip_suffix('Z') else { return false };
    if rest.is_empty() {
        return true;
    }
    let Some(seconds) = rest.strip_prefix(':') else { return false };
    let (whole, fraction) = seconds.split_once('.').map_or((seconds, None), |(w, f)| (w, Some(f)));
    let two_digits =
        whole.len() == 2 && whole.bytes().all(|b| b.is_ascii_digit()) && whole.parse::<u32>().unwrap_or(99) <= 59;
    two_digits && fraction.is_none_or(|f| !f.is_empty() && f.bytes().all(|b| b.is_ascii_digit()))
}

/// JSON as written by `JSON.stringify(doc, null, 2)`: two-space indent, whole numbers without `.0`.
pub fn serialize_document(document: &BudgetDocument) -> String {
    let mut value = serde_json::to_value(document).expect("documents serialize");
    whole_numbers_as_integers(&mut value);
    format!("{}\n", serde_json::to_string_pretty(&value).expect("values serialize"))
}

/// Writes `1800.0` as `1800`, like JavaScript does.
pub fn whole_numbers_as_integers(value: &mut Value) {
    match value {
        Value::Number(number) => {
            if let Some(float) = number.as_f64().filter(|_| number.is_f64())
                && float.fract() == 0.0
                && float.abs() < 9e15
            {
                *number = serde_json::Number::from(float as i64);
            }
        }
        Value::Array(items) => items.iter_mut().for_each(whole_numbers_as_integers),
        Value::Object(fields) => fields.values_mut().for_each(whole_numbers_as_integers),
        _ => {}
    }
}

pub fn latest_revision(document: &BudgetDocument) -> &Revision {
    document.revisions.last().expect("documents have at least one revision")
}

/// Appends a validated budget as the next version.
pub fn append_revision(
    document: &BudgetDocument,
    budget: &Budget,
    note: &str,
    now: &str,
) -> Result<BudgetDocument, InvalidDocument> {
    let budget = validate_budget(budget)?;
    let mut next = document.clone();
    next.revisions.push(Revision {
        version: latest_revision(document).version + 1,
        saved_at: now.to_owned(),
        note: note.trim().to_owned(),
        budget,
    });
    Ok(next)
}

/// Restores an older version by appending it as the newest one; nothing is lost.
pub fn restore_revision(document: &BudgetDocument, version: u32, now: &str) -> Result<BudgetDocument, InvalidDocument> {
    let Some(revision) = document.revisions.iter().find(|r| r.version == version) else {
        return Err(vec![ValidationIssue::new("", format!("Version {version} existiert nicht"))].into());
    };
    append_revision(document, &revision.budget, &format!("Wiederhergestellt aus Version {version}"), now)
}

pub fn file_name_for(document: &BudgetDocument) -> String {
    let safe: String = document.name.chars().map(|c| if r#"\/:*?"<>|"#.contains(c) { '-' } else { c }).collect();
    format!("{safe}.json")
}

/// True if the file on disk is no longer the state that was last read or
/// written, i.e. it was changed elsewhere (e.g. on another device via a synced folder).
pub fn is_changed_elsewhere(last_known: &BudgetDocument, on_disk: &BudgetDocument) -> bool {
    let known = latest_revision(last_known);
    let disk = latest_revision(on_disk);
    known.version != disk.version || known.saved_at != disk.saved_at
}

#[cfg(test)]
mod tests {
    use super::is_iso_datetime;

    #[test]
    fn accepts_iso_timestamps_in_utc() {
        assert!(is_iso_datetime("2026-11-28T10:00:00.000Z"));
        assert!(is_iso_datetime("2026-11-28T10:00:00Z"));
        assert!(!is_iso_datetime("2026-11-28T10:00:00+01:00"));
        assert!(!is_iso_datetime("2026-13-28T10:00:00Z"));
        assert!(!is_iso_datetime("gestern"));
    }
}
