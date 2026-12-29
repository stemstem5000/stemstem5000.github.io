//! How many times the own wealth closes the gap that AHV and PK leave. AHV and PK come anyway,
//! so 150 % of the need can mean that the wealth brings twice what it has to.

use crate::likelihood::{Change, Simulation};
use crate::plan::{CalendarDate, FinancialPlan};
use crate::summary::PensionSummary;

/// More often is not said: with a small gap the figure gets huge and means nothing.
pub const MOST_TIMES: f64 = 5.0;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct GapCoverage {
    /// What AHV and PK leave open per month, in today's money.
    pub gap_monthly: f64,
    /// How many times the wealth covers it, rounded down: to tenths, and to hundredths while it
    /// is less than once. At most [`MOST_TIMES`].
    pub times: f64,
    /// It is more than [`MOST_TIMES`].
    pub is_more: bool,
    /// None where there is no [`crate::likelihood()`].
    pub chance: Option<GapChance>,
}

/// In which share of the runs the money lasts.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct GapChance {
    /// With the whole gap covered: the likelihood of the plan.
    pub once: f64,
    /// With [`GapCoverage::times`] the gap to spend per month.
    pub times: f64,
}

/// For a (validated) plan in working life. None without a gap or anything to close it with, and
/// if the wealth does not even last until all pensions are paid: the gap is another one then.
pub fn gap_coverage(plan: &FinancialPlan, pension: &PensionSummary, as_of: CalendarDate) -> Option<GapCoverage> {
    let gap = pension.required_monthly - pension.state_monthly;
    let covered = pension.own_monthly / gap;
    let is_bridged = pension.bridge.as_ref().is_none_or(|bridge| bridge.is_enough);
    if plan.assumptions.is_retired() || gap < 1.0 || covered < 0.01 || !is_bridged {
        return None;
    }
    let steps = if covered < 1.0 { 100.0 } else { 10.0 };
    // Rounding must not turn exactly twice into 1.9 times.
    let times = ((covered * steps + 1e-6).floor() / steps).min(MOST_TIMES);
    let chance = Simulation::of(plan, as_of, &|_, _| None, Change::Nothing).map(|simulation| GapChance {
        once: simulation.lasts(),
        times: simulation.lasts_with(simulation.need() + (times - 1.0) * gap),
    });
    Some(GapCoverage { gap_monthly: gap, times, is_more: covered > MOST_TIMES, chance })
}
