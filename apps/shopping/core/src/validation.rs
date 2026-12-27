//! Validation of user input. Every list passes through here before it is saved.

use spaces_core::lang::tr;
use spaces_core::trf;
use std::collections::HashSet;

use serde::de::DeserializeOwned;
use serde_json::Value;
use spaces_core::dates::is_iso_date;

use crate::catalog::article_key;
use crate::model::{OTHER, ShoppingList};

pub const MAX_NAME_LENGTH: usize = 100;
pub const MAX_UNIT_LENGTH: usize = 40;
pub const MAX_ITEMS: usize = 2_000;
pub const MAX_ARTICLES: usize = 2_000;
pub const MAX_NOTE_LENGTH: usize = 200;
/// A recipe line kept with an item is cut to this.
pub const MAX_LINE_LENGTH: usize = 200;
pub const MAX_TAKEN: usize = 1_000;
pub const MAX_DEPARTMENTS: usize = 50;
pub const MAX_SHOPS: usize = 30;

pub use spaces_core::{ValidationIssue, js_length};

/// A valid, normalized list (names trimmed), or everything that is wrong with it.
pub type ValidationResult = Result<ShoppingList, Vec<ValidationIssue>>;

#[derive(Default)]
pub(crate) struct Issues(pub(crate) Vec<ValidationIssue>);

impl Issues {
    pub(crate) fn add(&mut self, path: impl Into<String>, message: impl Into<String>) {
        self.0.push(ValidationIssue::new(path, message));
    }

    /// Trims the text and checks its length; returns the trimmed text.
    pub(crate) fn text(&mut self, path: String, value: &str, empty: &str, max: usize) -> String {
        let trimmed = value.trim();
        if trimmed.is_empty() {
            self.add(path, empty);
        } else if js_length(trimmed) > max {
            self.add(path, trf!("Höchstens {max} Zeichen", "At most {max} characters"));
        }
        trimmed.to_owned()
    }

    pub(crate) fn max_length(&mut self, path: String, value: &str, max: usize) {
        if js_length(value) > max {
            self.add(path, trf!("Höchstens {max} Zeichen", "At most {max} characters"));
        }
    }
}

pub(crate) fn join(prefix: &str, path: &str) -> String {
    match (prefix.is_empty(), path.is_empty()) {
        (true, _) => path.to_owned(),
        (false, true) => prefix.to_owned(),
        (false, false) => format!("{prefix}.{path}"),
    }
}

pub fn validate_list(list: &ShoppingList) -> ValidationResult {
    let mut issues = Issues::default();
    let normalized = check_list(list, "", &mut issues);
    if issues.0.is_empty() { Ok(normalized) } else { Err(issues.0) }
}

/// Reads and checks a list from raw JSON (a file, the browser storage, a decrypted space).
pub fn validate_list_value(value: Value) -> ValidationResult {
    let list: ShoppingList = deserialize(value, "").map_err(|issue| vec![issue])?;
    validate_list(&list)
}

/// Deserializes with the path of the first problem, e.g. `items.0.name`.
pub(crate) fn deserialize<T: DeserializeOwned>(value: Value, prefix: &str) -> Result<T, ValidationIssue> {
    serde_path_to_error::deserialize(value).map_err(|error| {
        use serde_path_to_error::Segment;
        let segments: Vec<String> = error
            .path()
            .iter()
            .filter_map(|segment| match segment {
                Segment::Seq { index } => Some(index.to_string()),
                Segment::Map { key } => Some(key.clone()),
                Segment::Enum { variant } => Some(variant.clone()),
                Segment::Unknown => None,
            })
            .collect();
        ValidationIssue::new(
            join(prefix, &segments.join(".")),
            trf!("Ungültiger Wert ({})", "Invalid value ({})", error.inner()),
        )
    })
}

/// Checks `list` with all paths below `prefix`; returns the normalized list.
pub(crate) fn check_list(list: &ShoppingList, prefix: &str, issues: &mut Issues) -> ShoppingList {
    let mut list = list.clone();
    for (field, length, max) in [
        ("items", list.items.len(), MAX_ITEMS),
        // Two devices may finish a shopping trip at the same time.
        ("articles", list.articles.len(), 2 * MAX_ARTICLES),
        ("departments", list.departments.len(), MAX_DEPARTMENTS),
        ("shops", list.shops.len(), MAX_SHOPS),
    ] {
        if length > max {
            issues.add(join(prefix, field), trf!("Höchstens {max} Einträge", "At most {max} entries"));
        }
    }
    let mut ids = HashSet::new();
    for (i, item) in list.items.iter_mut().enumerate() {
        let path = |field: &str| join(prefix, &format!("items.{i}.{field}"));
        item.id = issues.text(path("id"), &item.id, tr("ID fehlt", "ID missing"), 64);
        if !ids.insert(item.id.clone()) {
            issues.add(path("id"), trf!("Doppelte ID \"{}\"", "Duplicate ID \"{}\"", item.id));
        }
        item.name = issues.text(path("name"), &item.name, tr("Name fehlt", "Name missing"), MAX_NAME_LENGTH);
        issues.max_length(path("unit"), &item.unit, MAX_UNIT_LENGTH);
        if item.amount.is_some_and(|a| !a.is_finite() || a <= 0.0) {
            issues.add(path("amount"), tr("Menge ungültig", "Invalid amount"));
        }
        issues.max_length(path("note"), &item.note, MAX_NOTE_LENGTH);
        if let Some(origin) = &item.origin {
            issues.max_length(path("origin.dish"), &origin.dish, MAX_LINE_LENGTH);
            issues.max_length(path("origin.line"), &origin.line, MAX_LINE_LENGTH);
        }
    }
    let mut keys = HashSet::new();
    for (i, article) in list.articles.iter_mut().enumerate() {
        let path = join(prefix, &format!("articles.{i}.name"));
        article.name = issues.text(path, &article.name, tr("Name fehlt", "Name missing"), MAX_NAME_LENGTH);
        // Only for reminders: what is wrong is left out, not an error.
        article.dates.retain(|d| is_iso_date(d));
        article.dates.sort();
        article.dates.dedup();
        article.later = article.later.take().filter(|d| is_iso_date(d));
    }
    // No error: a newer catalog may take two names for the same article.
    list.articles.retain(|a| keys.insert(article_key(&a.name)));
    // Only a reminder: what is wrong or too much is left out, not an error.
    let mut seen = HashSet::new();
    list.taken.retain(|t| is_iso_date(&t.date) && seen.insert(t.clone()));
    list.taken.truncate(MAX_TAKEN);
    let mut ids = HashSet::new();
    for (i, department) in list.departments.iter_mut().enumerate() {
        let path = |field: &str| join(prefix, &format!("departments.{i}.{field}"));
        department.id = issues.text(path("id"), &department.id, tr("ID fehlt", "ID missing"), 64);
        if !ids.insert(department.id.clone()) {
            issues.add(path("id"), trf!("Doppelte ID \"{}\"", "Duplicate ID \"{}\"", department.id));
        }
        department.name =
            issues.text(path("name"), &department.name, tr("Name fehlt", "Name missing"), MAX_NAME_LENGTH);
    }
    let mut shop_ids = HashSet::new();
    for (i, shop) in list.shops.iter_mut().enumerate() {
        let path = |field: &str| join(prefix, &format!("shops.{i}.{field}"));
        shop.id = issues.text(path("id"), &shop.id, tr("ID fehlt", "ID missing"), 64);
        if !shop_ids.insert(shop.id.clone()) {
            issues.add(path("id"), trf!("Doppelte ID \"{}\"", "Duplicate ID \"{}\"", shop.id));
        }
        shop.name = issues.text(path("name"), &shop.name, tr("Name fehlt", "Name missing"), MAX_NAME_LENGTH);
        // Somebody may have removed a department meanwhile.
        let mut seen = HashSet::new();
        shop.order.retain(|id| ids.contains(id) && seen.insert(id.clone()));
    }
    // Somebody may have removed the shop meanwhile.
    for article in &mut list.articles {
        article.shop = article.shop.take().filter(|id| shop_ids.contains(id));
    }
    if !ids.contains(OTHER) {
        issues.add(
            join(prefix, "departments"),
            tr("Die Abteilung für alles Übrige fehlt", "The department for everything else is missing"),
        );
    }
    list
}
