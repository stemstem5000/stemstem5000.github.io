//! Finanzplan: calculations, validation and file format, without any user interface.
//! Everything here is plain Rust and tested with `cargo test`.

pub mod chart;
pub mod checks;
pub mod math;
pub mod merge;
pub mod plan;
pub mod plan_edits;
pub mod projection;
pub mod returns;
pub mod shared;
pub mod storage;
pub mod summary;
pub mod validation;
pub mod wizard;

pub use checks::{CheckKind, CheckResult, run_checks};
pub use plan::*;
pub use plan_edits::*;
pub use projection::{Projection, ProjectionRow, RowKind, project_wealth, remaining_contribution_months};
pub use returns::{AssetPerformance, Performance, PerformanceSummary, YearResult, average_rate, compute_performance};
pub use summary::{PlanSummary, summarize_plan};
pub use validation::{ValidationIssue, ValidationResult, validate_plan, validate_plan_value};
pub use wizard::*;

#[derive(Clone, Debug, PartialEq)]
pub struct PlanEvaluation {
    pub projection: Projection,
    pub summary: PlanSummary,
    pub checks: Vec<CheckResult>,
    /// Actual returns from the recorded history.
    pub performance: Performance,
}

/// Computes all derived figures for a (validated) plan as of the given month.
pub fn evaluate_plan(plan: &FinancialPlan, as_of: CalendarDate) -> PlanEvaluation {
    let projection = project_wealth(plan, as_of);
    let summary = summarize_plan(plan, &projection);
    PlanEvaluation {
        checks: run_checks(plan, &projection, &summary, as_of),
        performance: compute_performance(plan),
        projection,
        summary,
    }
}

use spaces_core::{SpaceApp, Words};

/// How this app keeps its shared spaces (crate spaces).
pub const SPACE_APP: SpaceApp = SpaceApp {
    title: "Finanzplan",
    storage_prefix: "finanzapp",
    repo_owner: "stemstem5000",
    repo_name: "app-data",
    data_dir: "finance",
    registry_format: crate::shared::REGISTRY_FORMAT,
    admin_key: ("2NmzGh9nMk8sJcW8bzJ69SrQqWL13Xv4eucPrsJll80", "TJVpRU0DTXWoOPvLSIJHVUKooGYolEmKEr0XS6eDZrc"),
    words: Words {
        space: "Finanzplan",
        spaces: "Finanzpläne",
        of_space: "des Finanzplans",
        content: "den Finanzplan",
        example: "Vorsorge Anna",
        this_space: "Dieser Finanzplan",
        a_new_space: "einen neuen Finanzplan",
        a_space: "einem Finanzplan",
    },
};
