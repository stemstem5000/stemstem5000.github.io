//! A plan kept online, in an encrypted space (crate `spaces-core`).

use serde_json::Value;
use spaces_core::{SpaceDocument, ValidationIssue};

use crate::merge::merge_plans;
use crate::plan::FinancialPlan;
use crate::storage::migrations::migrate_plan;
use crate::validation::{validate_plan, validate_plan_value};

/// The format of the (old, signed) registry; finance plans never had one, but the apps share the setting.
pub const REGISTRY_FORMAT: &str = "finance-registry";

fn issues(found: Vec<crate::ValidationIssue>) -> Vec<ValidationIssue> {
    found.into_iter().map(|i| ValidationIssue::new(i.path, i.message)).collect()
}

impl SpaceDocument for FinancialPlan {
    const FILE_FORMAT: &'static str = "finance-plan-space";
    const CONTENT_KEY: &'static str = "plan";

    fn validate(value: Value) -> Result<Self, Vec<ValidationIssue>> {
        validate_plan_value(migrate_plan(value)).map_err(issues)
    }

    fn merge(base: &Self, mine: &Self, theirs: &Self) -> Self {
        merge_plans(base, mine, theirs)
    }

    fn check(&self) -> Result<Self, Vec<ValidationIssue>> {
        validate_plan(self).map_err(issues)
    }
}
