//! Finanzen (a Finanzplan): calculations, validation and file format, without any user interface.
//! Everything here is plain Rust and tested with `cargo test`.

pub mod asset_cases;
pub mod bridge;
pub mod capital_tax;
pub mod chart;
pub mod checks;
pub mod drawdown;
pub mod emergency_fund;
pub mod fund_comparison;
pub mod gap_coverage;
pub mod levers;
pub mod likelihood;
pub mod market;
pub mod math;
pub mod merge;
pub mod pensions;
pub mod plan;
pub mod plan_edits;
pub mod projection;
pub mod returns;
pub mod scenarios;
pub mod shared;
pub mod shift;
pub mod storage;
pub mod summary;
pub mod validation;
pub mod wealth_tax;
pub mod wizard;
pub mod yearly_limits;

pub use asset_cases::{AssetCases, asset_cases, more_than_saving};
pub use checks::{CheckKind, CheckResult, run_checks, run_drawdown_checks};
pub use drawdown::{Drawdown, DrawdownRow, OLDEST_AGE, Trend, YearFlows, draw_down, need_monthly, withdrawal_monthly};
pub use emergency_fund::{
    EMERGENCY_FUND_ID, EMERGENCY_FUND_NAME, emergency_fund_id, emergency_fund_return, is_blank, shown_name,
    with_emergency_fund,
};
pub use fund_comparison::{COMPARED, FundComparison, FundOutcome, FundStrategy, compare_with_fund};
pub use gap_coverage::{
    GapCoverage, IncomeChance, IncomeLevel, MOST_TIMES, NEARLY_CERTAIN, gap_coverage, income_chances,
};
pub use levers::{Lever, Leverage, Levers, broad_fund_return, levers};
pub use likelihood::{
    Likelihood, RUNS, Range, Runs, Safety, SteadyEnd, all_runs, likelihood, share_at_least, steady_ends,
};
pub use pensions::Pensions;
pub use plan::*;
pub use plan_edits::*;
pub use projection::{
    Projection, ProjectionRow, RowKind, YearGrowth, goal_reached_in, halfway_year, project_wealth, quarter_years,
    remaining_contribution_months, remaining_contributions, returns_lead_from, wealth_milestones, yearly_growth,
};
pub use returns::{AssetPerformance, Performance, PerformanceSummary, YearResult, average_rate, compute_performance};
pub use scenarios::{
    Course, Outcome, Scenario, Shock, case_assets, case_summary, chance_of_event, run_event, run_scenario, run_shock,
    saving_withdrawal_rate, scenario_course, shock_years,
};
pub use shift::{BOND_SHARES, Shift, ShiftOutcome, can_shift, chance_of_shift, run_shift, shift_periods};
pub use summary::{PlanSummary, summarize_plan};
pub use validation::{ValidationIssue, ValidationResult, describe_path, validate_plan, validate_plan_value};
pub use wizard::*;

#[derive(Clone, Debug, PartialEq)]
pub struct PlanEvaluation {
    pub projection: Projection,
    pub summary: PlanSummary,
    /// The years of retirement, if the plan is in retirement. `projection` then only
    /// has the past and the current year, without savings.
    pub drawdown: Option<Drawdown>,
    pub checks: Vec<CheckResult>,
    /// Actual returns from the recorded history.
    pub performance: Performance,
}

/// Computes all derived figures for a (validated) plan as of the given month.
pub fn evaluate_plan(plan: &FinancialPlan, as_of: CalendarDate) -> PlanEvaluation {
    if let Some(drawdown) = draw_down(plan, as_of) {
        return evaluate_retired(plan, drawdown, as_of);
    }
    let projection = project_wealth(plan, as_of);
    let summary = summarize_plan(plan, &projection);
    PlanEvaluation {
        checks: run_checks(plan, &projection, &summary, as_of),
        performance: compute_performance(plan, as_of),
        projection,
        summary,
        drawdown: None,
    }
}

fn evaluate_retired(plan: &FinancialPlan, drawdown: Drawdown, as_of: CalendarDate) -> PlanEvaluation {
    // As if working life ended with this year and nothing were saved any more.
    let mut today = plan.clone();
    today.assumptions.retirement_year = today.assumptions.current_year + 1.0;
    for asset in &mut today.assets {
        asset.monthly_contribution = 0.0;
    }
    let projection = project_wealth(&today, as_of);
    PlanEvaluation {
        checks: run_drawdown_checks(plan, &drawdown, as_of),
        performance: compute_performance(plan, as_of),
        summary: summarize_plan(&today, &projection),
        projection,
        drawdown: Some(drawdown),
    }
}

use spaces_core::app::{DATA_REPO, OWNER};
use spaces_core::{English, SpaceApp, Words};

/// How this app keeps its shared spaces (crate spaces).
pub const SPACE_APP: SpaceApp = SpaceApp {
    title: "Finanzen",
    storage_prefix: "finanzapp",
    repo_owner: OWNER,
    repo_name: DATA_REPO,
    data_dir: "finance",
    local_choice: true,
    words: Words {
        space: "Finanzplan",
        spaces: "Finanzpläne",
        of_space: "des Finanzplans",
        content: "den Finanzplan",
        example: "Anna",
        this_space: "Dieser Finanzplan",
        a_new_space: "einen neuen Finanzplan",
        a_space: "einem Finanzplan",
    },
    english: Some(English {
        title: "Finances",
        words: Words {
            space: "financial plan",
            spaces: "financial plans",
            of_space: "of the financial plan",
            content: "the financial plan",
            example: "Anna",
            this_space: "This financial plan",
            a_new_space: "a new financial plan",
            a_space: "a financial plan",
        },
    }),
};

/// A plan is about one person: their username as a name, «anna» as «Anna».
pub fn person_name(username: &str) -> String {
    if !username.chars().all(char::is_alphabetic) {
        return username.to_owned();
    }
    let mut chars = username.chars();
    chars.next().map(|c| c.to_uppercase().chain(chars).collect()).unwrap_or_default()
}
