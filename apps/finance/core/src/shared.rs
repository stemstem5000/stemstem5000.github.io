//! A plan kept online, in an encrypted space (crate `spaces-core`).

use serde_json::Value;
use spaces_core::{SpaceDocument, ValidationIssue};

use crate::merge::merge_plans;
use crate::plan::FinancialPlan;
use crate::storage::migrations::migrate_plan;
use crate::validation::{validate_plan, validate_plan_value};

fn issues(found: Vec<crate::ValidationIssue>) -> Vec<ValidationIssue> {
    found.into_iter().map(|i| ValidationIssue::new(i.path, i.message)).collect()
}

impl SpaceDocument for FinancialPlan {
    const FILE_FORMAT: &'static str = "finance-plan-space";
    const CONTENT_KEY: &'static str = "plan";
    /// 3: the costs and units of an asset, and the tax on wealth.
    const VERSION: u64 = 3;

    fn validate(value: Value) -> Result<Self, Vec<ValidationIssue>> {
        validate_plan_value(migrate_plan(value)).map_err(issues)
    }

    fn merge(base: &Self, mine: &Self, theirs: &Self) -> Self {
        merge_plans(base, mine, theirs)
    }

    fn separate_new_ids(base: &Self, mine: &Self, theirs: &Self) -> Self {
        crate::merge::separate_new_ids(base, mine, theirs)
    }

    fn check(&self) -> Result<Self, Vec<ValidationIssue>> {
        validate_plan(self).map_err(issues)
    }
}
