//! Moving a part of what fluctuates into bonds: step by step before retirement, or in
//! retirement from now on. Bonds bring less and fall less, so both sides are shown.

use crate::levers::{BOND_RETURN, BOND_VOLATILITY};
use crate::likelihood::{Change, Likelihood, Moved, Simulation};
use crate::plan::{Asset, CalendarDate, FinancialPlan, Risk};
use crate::projection::project_wealth_with;
use crate::scenarios::{Outcome, Scenario, plan_under, working_outcome};

/// What bonds lose in a stock market crash. A rounded assumption; it was more in 2022, when
/// interest rates rose, and nothing in 2008.
pub const BOND_CRASH_LOSS: f64 = 0.05;

/// The shares in bonds to compare, beginning with none.
pub const BOND_SHARES: [f64; 4] = [0.0, 0.25, 0.5, 0.75];

/// The same step every year, so that all of it is moved in the last year before retirement;
/// in retirement at once. It stays that way.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Shift {
    /// The share of everything that fluctuates.
    pub share: f64,
    /// Over how many years, the last one being the last before retirement.
    pub years: i32,
}

impl Shift {
    /// The share in bonds during `year`.
    fn moved(self, year: i32, last_year: i32) -> f64 {
        let steps = self.years - (last_year - year);
        self.share * (f64::from(steps) / f64::from(self.years.max(1))).clamp(0.0, 1.0)
    }
}

/// Whether there is anything to move: money in something that fluctuates.
pub fn can_shift(plan: &FinancialPlan) -> bool {
    plan.assets.iter().any(|a| a.risk() != Risk::Account && (a.balance > 0.0 || a.monthly_contribution > 0.0))
}

/// The periods to choose from for [`Shift::years`]: five or ten years, or what is left until
/// retirement if that is less. Empty in retirement, without a full year before it, and
/// without anything that fluctuates.
pub fn shift_periods(plan: &FinancialPlan) -> Vec<i32> {
    let a = &plan.assumptions;
    let left = a.retirement_year() - 1 - a.current_year();
    if a.is_retired() || left < 1 || !can_shift(plan) {
        return Vec::new();
    }
    let mut periods = [5, 10].map(|years: i32| years.min(left)).to_vec();
    periods.dedup();
    periods
}

/// How likely the money lasts in a (validated) plan with a part in bonds.
pub fn chance_of_shift(plan: &FinancialPlan, shift: Shift, as_of: CalendarDate) -> Option<Likelihood> {
    let a = &plan.assumptions;
    let last_year = a.retirement_year() - 1;
    let moved = |asset: &Asset, year: i32| {
        (asset.risk() != Risk::Account).then(|| Moved {
            share: if a.is_retired() { shift.share } else { shift.moved(year, last_year) },
            expected_return: BOND_RETURN,
            volatility: BOND_VOLATILITY,
        })
    };
    Some(Simulation::of(plan, as_of, &|_, _| None, Change::Moved(&moved))?.likelihood())
}

/// What moving a part does to the end of working life.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ShiftOutcome {
    /// Everything goes as expected.
    pub usual: Outcome,
    /// A crash in the last year before retirement.
    pub crash: Outcome,
}

/// How a (validated) plan of working life ends with a part in bonds, with the same return
/// every year, and with a crash in the last one.
pub fn run_shift(plan: &FinancialPlan, shift: Shift, as_of: CalendarDate) -> ShiftOutcome {
    let plan = plan_under(plan, Scenario::Base);
    let last_year = plan.assumptions.retirement_year() - 1;
    let end = |crash: bool| {
        let growth = |asset: &Asset, year: i32| {
            if asset.risk() == Risk::Account || year == plan.assumptions.current_year() {
                return None;
            }
            let brings = |expected: f64, loss: f64| if crash && year == last_year { -loss } else { expected };
            let own = brings(asset.expected_return, asset.risk().crash_loss());
            let moved = shift.moved(year, last_year);
            Some(1.0 + moved * brings(BOND_RETURN, BOND_CRASH_LOSS) + (1.0 - moved) * own)
        };
        working_outcome(&plan, &project_wealth_with(&plan, as_of, &growth))
    };
    ShiftOutcome { usual: end(false), crash: end(true) }
}
