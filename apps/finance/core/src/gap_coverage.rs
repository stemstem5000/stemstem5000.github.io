//! How many times the own wealth closes the gap that AHV and PK leave. AHV and PK come anyway,
//! so 150 % of the need can mean that the wealth brings twice what it has to.

use crate::likelihood::{Likelihood, Runs, share_at_least};
use crate::plan::FinancialPlan;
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
}

/// For a (validated) plan in working life. None without a gap or anything to close it with, and
/// if the wealth does not even last until all pensions are paid: the gap is another one then.
pub fn gap_coverage(plan: &FinancialPlan, pension: &PensionSummary) -> Option<GapCoverage> {
    let gap = pension.required_monthly - pension.state_monthly;
    let covered = pension.own_monthly / gap;
    let is_bridged = pension.bridge.as_ref().is_none_or(|bridge| bridge.is_enough);
    if plan.assumptions.is_retired() || gap < 1.0 || covered < 0.01 || !is_bridged {
        return None;
    }
    let steps = if covered < 1.0 { 100.0 } else { 10.0 };
    // Rounding must not turn exactly twice into 1.9 times.
    let times = ((covered * steps + 1e-6).floor() / steps).min(MOST_TIMES);
    Some(GapCoverage { gap_monthly: gap, times, is_more: covered > MOST_TIMES })
}

/// The share of the runs that counts as nearly certain.
pub const NEARLY_CERTAIN: f64 = 0.95;

/// What an amount per month stands for.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum IncomeLevel {
    /// What is there in [`NEARLY_CERTAIN`] of the runs.
    NearlyCertain,
    Need,
    /// The wealth covers the gap this many times.
    GapTimes(f64),
}

/// An amount to live on per month, and in which share of the runs the money lasts with it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct IncomeChance {
    pub level: IncomeLevel,
    pub amount: f64,
    pub lasts: f64,
}

/// What is nearly certain, the need and what the plan reaches, from the likeliest to the least
/// likely. Without what is about the same as the need.
pub fn income_chances(likely: &Likelihood, runs: &Runs, gap: Option<&GapCoverage>) -> Vec<IncomeChance> {
    let need = likely.need_monthly;
    let mut chances = vec![IncomeChance { level: IncomeLevel::Need, amount: need, lasts: likely.lasts }];
    // Rounded down, so that it is never less than this share of the runs.
    let place = ((1.0 - NEARLY_CERTAIN) * runs.monthly.len() as f64) as usize;
    if let Some(amount) = runs.monthly.get(place).filter(|amount| (*amount / need - 1.0).abs() >= 0.01) {
        chances.push(IncomeChance { level: IncomeLevel::NearlyCertain, amount: *amount, lasts: NEARLY_CERTAIN });
    }
    if let Some(gap) = gap.filter(|gap| gap.times != 1.0) {
        let amount = need + (gap.times - 1.0) * gap.gap_monthly;
        let lasts = share_at_least(&runs.monthly, amount);
        chances.push(IncomeChance { level: IncomeLevel::GapTimes(gap.times), amount, lasts });
    }
    chances.sort_by(|a, b| a.amount.total_cmp(&b.amount));
    chances
}
