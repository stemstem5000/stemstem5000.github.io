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
pub mod yearly;

pub use budget::*;
pub use checks::{CheckResult, run_checks};
pub use edits::*;
pub use flow::{Flow, FlowLink, FlowNode, FlowNodeKind, build_flow, without_items};
pub use merge::merge_budgets;
pub use summary::{BudgetSummary, CategorySummary, ItemSummary, category_total, summarize_budget};
pub use validation::{ValidationIssue, ValidationResult, describe_path, validate_budget, validate_budget_value};
pub use yearly::{MONTHS, yearly_budget};

/// What the overview shows for a month or a year.
#[derive(Clone, Debug, PartialEq)]
pub struct Figures {
    pub summary: BudgetSummary,
    pub flow: Flow,
}

#[derive(Clone, Debug, PartialEq)]
pub struct BudgetEvaluation {
    pub monthly: Figures,
    /// With the reserved income, which is not part of a month.
    pub yearly: Figures,
    pub checks: Vec<CheckResult>,
    pub reserved: Vec<ReservedIncome>,
}

fn figures(budget: &Budget) -> Figures {
    let summary = summarize_budget(budget);
    Figures { flow: build_flow(budget, &summary), summary }
}

/// Computes all derived figures for a (validated) budget.
pub fn evaluate_budget(budget: &Budget) -> BudgetEvaluation {
    let monthly = figures(budget);
    BudgetEvaluation {
        checks: run_checks(&monthly.summary),
        monthly,
        yearly: figures(&yearly_budget(budget)),
        reserved: budget.reserved.clone(),
    }
}

use spaces_core::app::{DATA_REPO, OWNER};
use spaces_core::{English, SpaceApp, Words};

/// How this app keeps its shared spaces (crate spaces).
pub const SPACE_APP: SpaceApp = SpaceApp {
    title: "Budget",
    storage_prefix: "budget-app",
    repo_owner: OWNER,
    repo_name: DATA_REPO,
    data_dir: "budget",
    local_choice: true,
    words: Words {
        space: "Budget",
        spaces: "Budgets",
        of_space: "des Budgets",
        content: "das Budget",
        example: "Budget 2027",
        this_space: "Dieses Budget",
        a_new_space: "ein neues Budget",
        a_space: "einem Budget",
    },
    english: Some(English {
        title: "Budget",
        words: Words {
            space: "budget",
            spaces: "budgets",
            of_space: "of the budget",
            content: "the budget",
            example: "Budget 2027",
            this_space: "This budget",
            a_new_space: "a new budget",
            a_space: "a budget",
        },
    }),
};

/// A name for a new budget: this year's, from October on the next one's.
/// `today` is `YYYY-MM-DD`.
pub fn suggested_name(today: &str) -> String {
    let mut parts = today.split('-').map(|p| p.parse::<u32>().unwrap_or(0));
    let (year, month) = (parts.next().unwrap_or(0), parts.next().unwrap_or(0));
    format!("Budget {}", if month >= 10 { year + 1 } else { year })
}
