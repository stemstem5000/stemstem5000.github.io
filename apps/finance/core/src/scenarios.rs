//! What if things go worse or better than expected? The plan recalculated with one
//! assumption changed at a time. Nothing of it is stored, and the plan stays as entered.

use crate::drawdown::draw_down_with;
use crate::plan::{Asset, CalendarDate, FinancialPlan};
use crate::projection::project_wealth_with;
use crate::summary::summarize_plan;

/// Percentage points the inflation is higher.
pub const HIGHER_INFLATION: f64 = 0.015;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Scenario {
    /// Returns below the expected ones, year after year.
    Bear,
    /// The plan as entered.
    Base,
    /// Returns above the expected ones, year after year.
    Bull,
    HigherInflation,
    /// One year with heavy losses at the worst moment, then the expected returns
    /// again, without making up for the loss.
    Crash,
}

impl Scenario {
    /// How the returns turn out over the years.
    pub const CASES: [Scenario; 3] = [Self::Bear, Self::Base, Self::Bull];
    /// Single things going wrong, with the expected returns otherwise.
    pub const STRESS_TESTS: [Scenario; 2] = [Self::HigherInflation, Self::Crash];

    /// The return per year of an asset, apart from the year of a crash.
    pub fn expected_return(self, asset: &Asset) -> f64 {
        let base = asset.expected_return;
        let spread = asset.risk().return_spread();
        match self {
            // An account does not go below zero; a loss that is planned stays.
            Scenario::Bear if base > 0.0 => (base - spread).max(0.0),
            Scenario::Bull => base + spread,
            _ => base,
        }
    }
}

/// How a scenario ends. All amounts in today's money.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Outcome {
    Working {
        /// Share of the need that pensions and wealth cover.
        coverage: f64,
        /// Per month; negative: the pension gap.
        surplus_monthly: f64,
    },
    Retired {
        /// The age at which the money no longer covers the need, if it does not last.
        runs_out_age: Option<i32>,
        until_age: i32,
        max_monthly: f64,
    },
}

impl Outcome {
    /// Whether the money is enough.
    pub fn is_enough(self) -> bool {
        match self {
            Outcome::Working { surplus_monthly, .. } => surplus_monthly >= 0.0,
            Outcome::Retired { runs_out_age, .. } => runs_out_age.is_none(),
        }
    }
}

/// Calculates a (validated) plan under a scenario; for working life or retirement,
/// whichever the plan is in.
pub fn run_scenario(plan: &FinancialPlan, scenario: Scenario, as_of: CalendarDate) -> Outcome {
    let mut plan = plan.clone();
    for asset in &mut plan.assets {
        // Chosen first: the estimate depends on the return.
        asset.risk = Some(asset.risk());
        asset.expected_return = scenario.expected_return(asset);
    }
    if scenario == Scenario::HigherInflation {
        plan.assumptions.inflation += HIGHER_INFLATION;
    }
    let crash = scenario == Scenario::Crash;
    if let Some(d) = draw_down_with(&plan, as_of, crash) {
        return Outcome::Retired { runs_out_age: d.runs_out_age, until_age: d.until_age, max_monthly: d.max_monthly };
    }
    let pension = summarize_plan(&plan, &project_wealth_with(&plan, as_of, crash)).pension;
    Outcome::Working { coverage: pension.coverage, surplus_monthly: pension.surplus_monthly }
}
