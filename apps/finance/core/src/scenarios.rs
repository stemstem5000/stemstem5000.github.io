//! What if things go worse than planned? The plan recalculated with one assumption
//! changed at a time. Nothing of it is stored, and the plan stays as entered.

use crate::drawdown::draw_down_with;
use crate::plan::{CalendarDate, FinancialPlan};
use crate::projection::project_wealth_with;
use crate::summary::summarize_plan;

/// Percentage points the expected returns are lower.
pub const LOWER_RETURN: f64 = 0.02;
/// Percentage points the inflation is higher.
pub const HIGHER_INFLATION: f64 = 0.015;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Scenario {
    /// The plan as entered, for comparison.
    Plan,
    LowerReturn,
    HigherInflation,
    /// One year with heavy losses at the worst moment, then the expected returns
    /// again, without making up for the loss.
    Crash,
}

impl Scenario {
    pub const ALL: [Scenario; 4] = [Self::Plan, Self::LowerReturn, Self::HigherInflation, Self::Crash];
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
    match scenario {
        Scenario::Plan | Scenario::Crash => {}
        Scenario::LowerReturn => {
            for asset in &mut plan.assets {
                // An account does not go below zero, a loss that is planned stays.
                if asset.expected_return > 0.0 {
                    asset.expected_return = (asset.expected_return - LOWER_RETURN).max(0.0);
                }
            }
        }
        Scenario::HigherInflation => plan.assumptions.inflation += HIGHER_INFLATION,
    }
    let crash = scenario == Scenario::Crash;
    if let Some(d) = draw_down_with(&plan, as_of, crash) {
        return Outcome::Retired { runs_out_age: d.runs_out_age, until_age: d.until_age, max_monthly: d.max_monthly };
    }
    let pension = summarize_plan(&plan, &project_wealth_with(&plan, as_of, crash)).pension;
    Outcome::Working { coverage: pension.coverage, surplus_monthly: pension.surplus_monthly }
}
