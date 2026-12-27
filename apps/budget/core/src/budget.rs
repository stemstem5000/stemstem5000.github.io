//! Core data model: everything the user enters. Totals, shares and the flow
//! diagram are derived from a Budget and never stored (single source of truth).
//! All amounts are CHF per month, except [`ReservedIncome`], which is per year.
//!
//! Field names and order are those of the stored files (see tests/storage.rs).

use serde::{Deserialize, Deserializer, Serialize};

/// Reads an amount; `null` becomes NaN. An unfinished input (e.g. an empty
/// field kept in the browser's working copy) is stored as `null`, and
/// validation then reports it at the right field instead of rejecting the whole file.
fn amount<'de, D: Deserializer<'de>>(deserializer: D) -> Result<f64, D::Error> {
    Ok(Option::<f64>::deserialize(deserializer)?.unwrap_or(f64::NAN))
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Income {
    pub id: String,
    pub name: String,
    #[serde(deserialize_with = "amount")]
    pub amount: f64,
}

/// Income that comes once a year and is already set aside, e.g. a 13th salary
/// kept for the tax bill. It is not part of the monthly budget; the figures of
/// the year count it both as income and as spent (see `yearly_budget`).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ReservedIncome {
    pub id: String,
    pub name: String,
    /// CHF per year.
    #[serde(deserialize_with = "amount")]
    pub amount: f64,
    /// What it is kept for, e.g. «Steuern»; may be empty.
    #[serde(default)]
    pub purpose: String,
}

/// A single expense line inside a category, e.g. «Netflix» in «Abos».
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ExpenseItem {
    pub id: String,
    pub name: String,
    #[serde(deserialize_with = "amount")]
    pub amount: f64,
}

/// A spending category. With items, its total is the sum of the items;
/// without items, `amount` is the total (e.g. a single «Miete»).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Category {
    pub id: String,
    pub name: String,
    #[serde(deserialize_with = "amount")]
    pub amount: f64,
    pub items: Vec<ExpenseItem>,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Budget {
    pub incomes: Vec<Income>,
    pub categories: Vec<Category>,
    /// Left out of the file while empty, so budgets without it stay as they were.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub reserved: Vec<ReservedIncome>,
}
