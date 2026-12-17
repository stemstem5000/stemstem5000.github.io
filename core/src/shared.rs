//! A budget kept in a shared, encrypted space (crate `spaces-core`).

use serde_json::Value;
use spaces_core::{SpaceDocument, ValidationIssue};

use crate::budget::Budget;
use crate::merge::merge_budgets;
use crate::validation::{validate_budget, validate_budget_value};

/// The format of the registry of budget spaces; the admin signs it with this name.
pub const REGISTRY_FORMAT: &str = "budget-registry";

impl SpaceDocument for Budget {
    const FILE_FORMAT: &'static str = "budget-space";
    const CONTENT_KEY: &'static str = "budget";

    fn validate(value: Value) -> Result<Self, Vec<ValidationIssue>> {
        validate_budget_value(value)
    }

    fn merge(base: &Self, mine: &Self, theirs: &Self) -> Self {
        merge_budgets(base, mine, theirs)
    }

    fn check(&self) -> Result<Self, Vec<ValidationIssue>> {
        validate_budget(self)
    }
}
