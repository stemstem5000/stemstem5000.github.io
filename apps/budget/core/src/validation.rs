//! Validation of user input. Every budget passes through here before it is
//! saved or evaluated, so derived figures always rest on consistent data.

use spaces_core::lang::tr;
use spaces_core::trf;
use std::collections::HashSet;

use serde::de::DeserializeOwned;
use serde_json::Value;

use crate::budget::Budget;
use crate::format::format_amount;

pub const MAX_AMOUNT: f64 = 100_000_000.0;

/// A problem at a dotted path, e.g. `categories.0.items.1.amount` (shared with `spaces-core`).
pub use spaces_core::ValidationIssue;

/// A valid, normalized budget (ids and names trimmed), or everything that is wrong with it.
pub type ValidationResult = Result<Budget, Vec<ValidationIssue>>;

#[derive(Default)]
pub(crate) struct Issues(pub(crate) Vec<ValidationIssue>);

impl Issues {
    pub(crate) fn add(&mut self, path: impl Into<String>, message: impl Into<String>) {
        self.0.push(ValidationIssue::new(path, message));
    }

    /// Trims the text and checks its length; returns the trimmed text.
    pub(crate) fn text(&mut self, path: impl Into<String>, value: &str, empty: &str, max_chars: usize) -> String {
        let trimmed = value.trim();
        let length = trimmed.chars().count();
        if length == 0 {
            self.add(path, empty);
        } else if length > max_chars {
            self.add(path, trf!("Höchstens {max_chars} Zeichen", "At most {max_chars} characters"));
        }
        trimmed.to_owned()
    }

    fn amount(&mut self, path: impl Into<String>, value: f64) {
        let message = if !value.is_finite() {
            tr("Zahl erwartet", "Number expected").to_owned()
        } else if value < 0.0 {
            tr("Darf nicht negativ sein", "Cannot be negative").to_owned()
        } else if value > MAX_AMOUNT {
            trf!("Darf höchstens {} sein", "Can be at most {}", format_amount(MAX_AMOUNT))
        } else {
            return;
        };
        self.add(path, message);
    }

    fn id(&mut self, path: impl Into<String>, value: &str) -> String {
        self.text(path, value, tr("ID fehlt", "ID missing"), 64)
    }

    fn name(&mut self, path: impl Into<String>, value: &str) -> String {
        self.text(path, value, tr("Name fehlt", "Name missing"), 100)
    }
}

/// Checks a budget and returns it normalized (ids and names trimmed).
pub fn validate_budget(budget: &Budget) -> ValidationResult {
    let mut issues = Issues::default();
    let normalized = check_budget(budget, "", &mut issues);
    if issues.0.is_empty() { Ok(normalized) } else { Err(issues.0) }
}

/// Reads and checks a budget from raw JSON (e.g. the browser storage).
pub fn validate_budget_value(value: Value) -> ValidationResult {
    let budget: Budget = deserialize(value, "").map_err(|issue| vec![issue])?;
    validate_budget(&budget)
}

/// Deserializes with the path of the first problem, e.g. `incomes.0.name`.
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
        let message = trf!("Ungültiger Wert ({})", "Invalid value ({})", error.inner());
        ValidationIssue::new(join(prefix, &segments.join(".")), message)
    })
}

fn join(prefix: &str, path: &str) -> String {
    match (prefix.is_empty(), path.is_empty()) {
        (true, _) => path.to_owned(),
        (false, true) => prefix.to_owned(),
        (false, false) => format!("{prefix}.{path}"),
    }
}

/// Checks `budget` with all paths below `prefix`; returns the normalized budget.
pub(crate) fn check_budget(budget: &Budget, prefix: &str, issues: &mut Issues) -> Budget {
    let at = |path: String| join(prefix, &path);
    let mut normalized = budget.clone();
    let mut ids = HashSet::new();
    let mut unique = |id: &str, path: String, issues: &mut Issues| {
        if !ids.insert(id.to_owned()) {
            issues.add(path, trf!("Doppelte ID \"{id}\"", "Duplicate ID \"{id}\""));
        }
    };

    for (i, income) in normalized.incomes.iter_mut().enumerate() {
        income.id = issues.id(at(format!("incomes.{i}.id")), &income.id);
        income.name = issues.name(at(format!("incomes.{i}.name")), &income.name);
        issues.amount(at(format!("incomes.{i}.amount")), income.amount);
        unique(&income.id, at(format!("incomes.{i}.id")), issues);
    }
    for (c, category) in normalized.categories.iter_mut().enumerate() {
        category.id = issues.id(at(format!("categories.{c}.id")), &category.id);
        category.name = issues.name(at(format!("categories.{c}.name")), &category.name);
        issues.amount(at(format!("categories.{c}.amount")), category.amount);
        unique(&category.id, at(format!("categories.{c}.id")), issues);
        for (i, item) in category.items.iter_mut().enumerate() {
            item.id = issues.id(at(format!("categories.{c}.items.{i}.id")), &item.id);
            item.name = issues.name(at(format!("categories.{c}.items.{i}.name")), &item.name);
            issues.amount(at(format!("categories.{c}.items.{i}.amount")), item.amount);
            unique(&item.id, at(format!("categories.{c}.items.{i}.id")), issues);
        }
    }
    for (r, reserved) in normalized.reserved.iter_mut().enumerate() {
        reserved.id = issues.id(at(format!("reserved.{r}.id")), &reserved.id);
        reserved.name = issues.name(at(format!("reserved.{r}.name")), &reserved.name);
        issues.amount(at(format!("reserved.{r}.amount")), reserved.amount);
        reserved.purpose = reserved.purpose.trim().to_owned();
        if reserved.purpose.chars().count() > 100 {
            issues.add(at(format!("reserved.{r}.purpose")), tr("Höchstens 100 Zeichen", "At most 100 characters"));
        }
        unique(&reserved.id, at(format!("reserved.{r}.id")), issues);
    }
    normalized
}

/// Where an issue is, in the words of the form: «Lohn – Betrag», «Wohnen, Miete – Name».
/// Unknown paths are returned as they are.
pub fn describe_path(budget: &Budget, path: &str) -> String {
    let named = |name: Option<&String>, kind: &str, index: usize| match name.map(|n| n.trim()) {
        Some(name) if !name.is_empty() => name.to_owned(),
        _ => format!("{kind} {}", index + 1),
    };
    let label = |field: &str| match field {
        "name" => Some(tr("Name", "Name")),
        "amount" => Some(tr("Betrag", "Amount")),
        "purpose" => Some(tr("Reserviert für", "Reserved for")),
        _ => None,
    };
    let parts: Vec<&str> = path.split('.').collect();
    let described = match parts.as_slice() {
        ["incomes", i, field] => i.parse::<usize>().ok().zip(label(field)).map(|(i, label)| {
            format!("{} – {label}", named(budget.incomes.get(i).map(|x| &x.name), tr("Einkommen", "Income"), i))
        }),
        ["reserved", r, field] => r.parse::<usize>().ok().zip(label(field)).map(|(r, label)| {
            format!(
                "{} – {label}",
                named(budget.reserved.get(r).map(|x| &x.name), tr("Reservierter Lohn", "Reserved salary"), r)
            )
        }),
        ["categories", c, rest @ ..] => c.parse::<usize>().ok().and_then(|c| {
            let category = budget.categories.get(c);
            let category_name = named(category.map(|x| &x.name), tr("Kategorie", "Category"), c);
            match rest {
                [field] => label(field).map(|label| format!("{category_name} – {label}")),
                ["items", i, field] => i.parse::<usize>().ok().zip(label(field)).map(|(i, label)| {
                    let item = category.and_then(|x| x.items.get(i)).map(|x| &x.name);
                    format!("{category_name}, {} – {label}", named(item, tr("Position", "Item"), i))
                }),
                _ => None,
            }
        }),
        _ => None,
    };
    described.unwrap_or_else(|| path.to_owned())
}
