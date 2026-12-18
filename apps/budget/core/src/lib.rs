//! Budget: data model, evaluation, chart geometry and file format, without any user interface.
//! Everything here is plain Rust and tested with `cargo test`.

pub mod budget;
pub mod checks;
pub mod donut;
pub mod edits;
pub mod flow;
pub mod format;
pub mod math;
pub mod merge;
pub mod sankey;
pub mod shared;
pub mod storage;
pub mod summary;
pub mod validation;
pub mod wizard;

pub use budget::*;
pub use checks::{CheckResult, run_checks};
pub use edits::*;
pub use flow::{Flow, FlowLink, FlowNode, FlowNodeKind, build_flow, without_items};
pub use merge::merge_budgets;
pub use summary::{BudgetSummary, CategorySummary, ItemSummary, category_total, summarize_budget};
pub use validation::{ValidationIssue, ValidationResult, validate_budget, validate_budget_value};

#[derive(Clone, Debug, PartialEq)]
pub struct BudgetEvaluation {
    pub summary: BudgetSummary,
    pub flow: Flow,
    pub checks: Vec<CheckResult>,
}

/// Computes all derived figures for a (validated) budget.
pub fn evaluate_budget(budget: &Budget) -> BudgetEvaluation {
    let summary = summarize_budget(budget);
    BudgetEvaluation { flow: build_flow(budget, &summary), checks: run_checks(&summary), summary }
}

use spaces_core::{SpaceApp, Words};

/// How this app keeps its shared spaces (crate spaces).
pub const SPACE_APP: SpaceApp = SpaceApp {
    title: "Budget",
    storage_prefix: "budget-app",
    repo_owner: "stemstem5000",
    repo_name: "app-data",
    data_dir: "budget",
    registry_format: crate::shared::REGISTRY_FORMAT,
    admin_key: ("2NmzGh9nMk8sJcW8bzJ69SrQqWL13Xv4eucPrsJll80", "TJVpRU0DTXWoOPvLSIJHVUKooGYolEmKEr0XS6eDZrc"),
    words: Words {
        space: "Budget",
        spaces: "Budgets",
        of_space: "des Budgets",
        content: "das Budget",
        example: "Haushalt Bern",
        this_space: "Dieses Budget",
        a_new_space: "ein neues Budget",
        a_space: "einem Budget",
    },
};
