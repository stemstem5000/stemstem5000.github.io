//! Core data model: everything the user enters. Totals, shares and the flow
//! diagram are derived from a Budget and never stored (single source of truth).
//! All amounts are CHF per month.
//!
//! Field names and order match the JSON of the TypeScript app.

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
}
