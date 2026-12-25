//! What if things go worse or better than expected? The plan recalculated with one
//! assumption changed at a time. Nothing of it is stored, and the plan stays as entered.

use crate::drawdown::{Drawdown, Trend, draw_down_with};
use crate::plan::{Asset, CalendarDate, FinancialPlan, Risk};
use crate::projection::{Projection, project_wealth_with};
use crate::summary::summarize_plan;

/// Years a broad stock market takes after a crash to be back where it was. Rounded
/// assumption: with dividends it took about six years after 2007, longer after 2000.
pub const RECOVERY_YEARS: i32 = 6;

/// What a broad world ETF is assumed to bring per year: the savings for crypto go there once
/// it is worthless. On the careful side, the same as the app proposes for a new asset.
pub const WORLD_ETF_RETURN: f64 = 0.05;

/// Percentage points the inflation is higher.
pub const HIGHER_INFLATION: f64 = 0.015;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Scenario {
    /// Saved but not invested: accounts keep their interest, everything else brings nothing.
    SavingOnly,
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
    /// Crypto becomes worthless at the worst moment; everything else goes as expected.
    CryptoWorthless,
}

impl Scenario {
    /// How the returns turn out over the years, compared with not investing at all.
    pub const CASES: [Scenario; 4] = [Self::SavingOnly, Self::Bear, Self::Base, Self::Bull];
    /// Single things going wrong, with the expected returns otherwise; the end of crypto
    /// only for a plan with crypto in it.
    pub fn stress_tests(plan: &FinancialPlan) -> Vec<Scenario> {
        let has_crypto =
            plan.assets.iter().any(|a| a.risk() == Risk::Crypto && (a.balance > 0.0 || a.monthly_contribution > 0.0));
        [Self::HigherInflation, Self::Crash].into_iter().chain(has_crypto.then_some(Self::CryptoWorthless)).collect()
    }

    /// The share an asset loses in the year things go wrong; None: that year is like any other.
    pub fn loss(self, asset: &Asset) -> Option<f64> {
        match self {
            Scenario::Crash => Some(asset.risk().crash_loss()),
            Scenario::CryptoWorthless => (asset.risk() == Risk::Crypto).then_some(1.0),
            _ => None,
        }
    }

    /// The return per year of an asset, apart from the year of a crash.
    pub fn expected_return(self, asset: &Asset) -> f64 {
        let base = asset.expected_return;
        let spread = asset.risk().return_spread();
        match self {
            Scenario::SavingOnly if asset.risk() != Risk::Account => 0.0,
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
        trend: Trend,
        /// The age the money lasts to, also beyond `until_age`; None: longer than anyone needs.
        lasts_until_age: Option<i32>,
        /// The wealth left at `until_age`.
        left: f64,
        max_withdrawal: f64,
    },
}

impl From<&Drawdown> for Outcome {
    fn from(d: &Drawdown) -> Self {
        Outcome::Retired {
            runs_out_age: d.runs_out_age,
            until_age: d.until_age,
            max_monthly: d.max_monthly,
            trend: d.trend,
            lasts_until_age: d.lasts_until_age,
            left: d.available_at_end,
            max_withdrawal: d.max_withdrawal(),
        }
    }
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

/// How the wealth develops year by year; for working life or retirement, whichever
/// the plan is in.
#[derive(Clone, Debug, PartialEq)]
pub enum Course {
    Working(Projection),
    Retired(Drawdown),
}

/// The plan with the assumptions of a scenario, apart from the crash.
fn plan_under(plan: &FinancialPlan, scenario: Scenario) -> FinancialPlan {
    let mut plan = plan.clone();
    for asset in &mut plan.assets {
        // Chosen first: the estimate depends on the return.
        asset.risk = Some(asset.risk());
        asset.expected_return = scenario.expected_return(asset);
    }
    if scenario == Scenario::HigherInflation {
        plan.assumptions.inflation += HIGHER_INFLATION;
    }
    plan
}

/// A loss in working life in a year of choice.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Shock {
    /// [`Scenario::Crash`] or [`Scenario::CryptoWorthless`].
    pub scenario: Scenario,
    pub year: i32,
    /// Whether broad investments are back where they were after [`RECOVERY_YEARS`]. Single
    /// stocks and crypto are not: nobody can count on that.
    pub recovers: bool,
}

impl Shock {
    /// The factor on the balance of an asset in a year that is not as expected.
    fn growth(self, asset: &Asset, year: i32) -> Option<f64> {
        let left = 1.0 - self.scenario.loss(asset)?;
        let expected = 1.0 + asset.expected_return;
        match year - self.year {
            ..0 => None,
            0 => Some(left),
            // What would have gone into crypto goes into a world ETF from then on.
            _ if self.scenario == Scenario::CryptoWorthless => Some(1.0 + WORLD_ETF_RETURN),
            1..=RECOVERY_YEARS if self.recovers && matches!(asset.risk(), Risk::Mixed | Risk::Stocks) => {
                Some((1.0 / left).powf(1.0 / f64::from(RECOVERY_YEARS)).max(expected))
            }
            _ => None,
        }
    }
}

/// Moments to compare a shock at: next year, halfway, five years before the last year
/// before retirement, and that year. Fewer if they coincide.
pub fn shock_years(plan: &FinancialPlan) -> Vec<i32> {
    let (first, last) = (plan.assumptions.current_year() + 1, plan.assumptions.retirement_year() - 1);
    let mut years: Vec<i32> =
        [first, i32::midpoint(first, last), last - 5, last].into_iter().filter(|y| (first..=last).contains(y)).collect();
    years.sort_unstable();
    years.dedup();
    years
}

/// How a (validated) plan of working life ends with a shock.
pub fn run_shock(plan: &FinancialPlan, shock: Shock, as_of: CalendarDate) -> Outcome {
    let plan = plan_under(plan, shock.scenario);
    let projection = project_wealth_with(&plan, as_of, &|asset, year| shock.growth(asset, year));
    working_outcome(&plan, &projection)
}

fn working_outcome(plan: &FinancialPlan, projection: &Projection) -> Outcome {
    let pension = summarize_plan(plan, projection).pension;
    Outcome::Working { coverage: pension.coverage, surplus_monthly: pension.surplus_monthly }
}

fn course_of(plan: &FinancialPlan, scenario: Scenario, as_of: CalendarDate) -> Course {
    let loss = |asset: &Asset| scenario.loss(asset);
    match draw_down_with(plan, as_of, &loss) {
        Some(drawdown) => Course::Retired(drawdown),
        None => {
            // The worst moment: the most money is invested and no time is left to recover.
            let shock = Shock { scenario, year: plan.assumptions.retirement_year() - 1, recovers: false };
            Course::Working(project_wealth_with(plan, as_of, &|asset, year| shock.growth(asset, year)))
        }
    }
}

/// The years of a (validated) plan under a scenario.
pub fn scenario_course(plan: &FinancialPlan, scenario: Scenario, as_of: CalendarDate) -> Course {
    course_of(&plan_under(plan, scenario), scenario, as_of)
}

/// How a (validated) plan ends under a scenario.
pub fn run_scenario(plan: &FinancialPlan, scenario: Scenario, as_of: CalendarDate) -> Outcome {
    let plan = plan_under(plan, scenario);
    match course_of(&plan, scenario, as_of) {
        Course::Retired(d) => {
            Outcome::from(&d)
        }
        Course::Working(projection) => working_outcome(&plan, &projection),
    }
}
