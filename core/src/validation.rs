//! Validation of user input. Every budget passes through here before it is
//! saved or evaluated, so derived figures always rest on consistent data.

use std::collections::HashSet;

use serde::de::DeserializeOwned;
use serde_json::Value;

use crate::budget::Budget;
use crate::format::format_amount;

pub const MAX_AMOUNT: f64 = 100_000_000.0;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ValidationIssue {
    /// Dotted path to the field, e.g. `categories.0.items.1.amount`.
    pub path: String,
    pub message: String,
}

impl ValidationIssue {
    pub fn new(path: impl Into<String>, message: impl Into<String>) -> Self {
        Self { path: path.into(), message: message.into() }
    }
}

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
            self.add(path, format!("Höchstens {max_chars} Zeichen"));
        }
        trimmed.to_owned()
    }

    fn amount(&mut self, path: impl Into<String>, value: f64) {
        let message = if !value.is_finite() {
            "Zahl erwartet".to_owned()
        } else if value < 0.0 {
            "Darf nicht negativ sein".to_owned()
        } else if value > MAX_AMOUNT {
            format!("Darf höchstens {} sein", format_amount(MAX_AMOUNT))
        } else {
            return;
        };
        self.add(path, message);
    }

    fn id(&mut self, path: impl Into<String>, value: &str) -> String {
        self.text(path, value, "ID fehlt", 64)
    }

    fn name(&mut self, path: impl Into<String>, value: &str) -> String {
        self.text(path, value, "Name fehlt", 100)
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
        let message = format!("Ungültiger Wert ({})", error.inner());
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
            issues.add(path, format!("Doppelte ID \"{id}\""));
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
    normalized
}
