//! Living off pensions and wealth in retirement: what is taken from the wealth per month
//! is entered, and with AHV and PK it is what the person lives on (the need). Does the
//! wealth grow, stay or shrink, and if it shrinks, until when does it last?
//!
//! Year by year until the planned age:
//! - The need rises with inflation, unless the withdrawal is to stay the same in francs:
//!   then the need is what the pensions of the year and that amount add up to.
//! - AHV rises with inflation too (it is adjusted to prices and wages). The PK
//!   pension stays the same in francs, as most Pensionskassen do not adjust running
//!   pensions, so it loses purchasing power.
//! - Before 65 the AHV may be still to come (`ahv_starts_later`). The need stays the same,
//!   so the assets pay more until then.
//! - What is still in the pillar 3a counts without the tax on drawing it.
//! - What the pensions do not cover is taken from the assets, in proportion to their
//!   balances and at the start of the year (cautious: that money earns no return).
//! - Pensions beyond the need count as spent; they do not add to the wealth.
//! - Cash stays untouched as a reserve unless it counts for retirement.
//!
//! The current year only takes the months still to come and, like the projection
//! before retirement, adds no return.

use crate::capital_tax::{PayoutTax, payout_tax_today};
use crate::math::{growth_factor, safe_divide, sum};
use crate::pensions::{AHV_PAYMENTS_PER_YEAR, PENSION_FUND_PAYMENTS_PER_YEAR};
use crate::plan::{Amounts, Asset, AssetCategory, Assumptions, CalendarDate, FinancialPlan, Phase};
use crate::projection::{RowKind, remaining_contribution_months};

/// The share an asset loses in the first full year; None: it brings its expected return.
type LossOf<'a> = &'a dyn Fn(&Asset) -> Option<f64>;

/// Shortfalls below this many francs a year are rounding.
const TOLERANCE: f64 = 0.01;

/// Money in and out during a year, in francs of that year.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct YearFlows {
    pub need: f64,
    pub pensions: f64,
    /// Taken from the assets.
    pub withdrawal: f64,
    /// Need that neither pensions nor assets cover.
    pub shortfall: f64,
}

#[derive(Clone, Debug, PartialEq)]
pub struct DrawdownRow {
    pub year: i32,
    pub age: i32,
    pub kind: RowKind,
    /// Year-end balance per asset id.
    pub balances: Amounts,
    pub total: f64,
    /// `total` in today's purchasing power (past years: as recorded).
    pub total_real: f64,
    /// None for past years.
    pub flows: Option<YearFlows>,
}

/// Beyond this age nobody needs to know whether the money lasts.
pub const OLDEST_AGE: i32 = 110;

/// Up to this change until the planned age the wealth counts as staying the same.
const STAYS_WITHIN: f64 = 0.1;

/// What becomes of the wealth until the planned age, in today's purchasing power.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Trend {
    Grows,
    Stays,
    Shrinks,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Drawdown {
    pub rows: Vec<DrawdownRow>,
    /// The age the plan reaches to.
    pub until_age: i32,
    /// The first year the money does not cover the need, if there is one.
    pub runs_out: Option<i32>,
    pub runs_out_age: Option<i32>,
    pub trend: Trend,
    /// The first year without enough money, looking beyond `until_age` up to [`OLDEST_AGE`].
    pub lasts_until: Option<i32>,
    pub lasts_until_age: Option<i32>,
    /// What is left of `available` at `until_age`, in today's purchasing power.
    pub available_at_end: f64,
    /// Lived on per month: pensions and withdrawal.
    pub need_monthly: f64,
    /// AHV + PK per month today, averaged over the year (13 AHV pensions).
    pub pensions_monthly: f64,
    /// The year from which the AHV pays, if it does not yet, and the pension per month then,
    /// in today's money and averaged over the year.
    pub ahv_to_come: Option<(i32, f64)>,
    /// Taken from the assets per month today.
    pub withdrawal_monthly: f64,
    /// Whether that amount stays the same in francs instead of rising with inflation.
    pub withdrawal_stays_same: bool,
    /// The most that can be spent per month, in today's money, so that it lasts until `until_age`.
    pub max_monthly: f64,
    /// The most that can be taken from the assets per month without the wealth shrinking
    /// until `until_age`; None if it shrinks even without taking anything.
    pub keeping_withdrawal: Option<f64>,
    /// Wealth that is available for spending today (without a cash reserve and `payout_tax`).
    pub available: f64,
    /// The tax on what is still in the pillar 3a.
    pub payout_tax: Option<PayoutTax>,
}

impl Drawdown {
    /// The most that can be taken from the assets per month so that it lasts until `until_age`.
    pub fn max_withdrawal(&self) -> f64 {
        (self.max_monthly - self.pensions_monthly).max(0.0)
    }

    /// The cash of `wealth` that stays as a reserve.
    pub fn reserve(&self, wealth: f64) -> f64 {
        wealth - self.available - self.payout_tax.map_or(0.0, |t| t.tax)
    }

    /// Nothing to take from and nothing to be taken: there is no wealth that could run out.
    pub fn lives_on_pensions(&self) -> bool {
        self.available <= 0.0 && self.withdrawal_monthly <= 0.0
    }

    /// Change of the wealth until `until_age`, in today's purchasing power, e.g. -0.3.
    pub fn change(&self) -> f64 {
        safe_divide(self.available_at_end - self.available, self.available)
    }
}

/// Whether withdrawals are taken from this asset. Cash always stays as a reserve:
/// a cushion is needed in retirement too.
pub(crate) fn is_spendable(asset: &Asset) -> bool {
    asset.category != AssetCategory::Cash
}

/// The first year with an AHV pension, if someone in retirement does not get it yet.
pub fn ahv_to_come(a: &Assumptions) -> Option<i32> {
    a.ahv_start_year().filter(|start| a.ahv_starts_later && *start > a.current_year())
}

/// AHV and PK in the year `years` from now, per month averaged over the year.
pub fn pensions_monthly(a: &Assumptions, years: f64) -> f64 {
    let year = a.current_year() + years as i32;
    let ahv = if ahv_to_come(a).is_none_or(|start| year >= start) { a.ahv_monthly.unwrap_or(0.0) } else { 0.0 };
    let ahv = ahv * AHV_PAYMENTS_PER_YEAR / 12.0;
    // Who stopped before 58 waits for the money of the Pensionskasse, too.
    let fund_waits =
        a.ahv_starts_later && year < a.pension_fund_start_year() && a.retirement_year() <= a.current_year();
    let pension_fund = if fund_waits { 0.0 } else { a.pension_fund_monthly.unwrap_or(0.0) };
    let pension_fund = pension_fund * PENSION_FUND_PAYMENTS_PER_YEAR / 12.0;
    ahv * growth_factor(a.inflation, years) + pension_fund
}

/// What is taken from the assets per month today; None if neither it nor, in older plans,
/// the need has been entered.
pub fn withdrawal_monthly(a: &Assumptions) -> Option<f64> {
    a.monthly_withdrawal.or_else(|| a.monthly_need.map(|need| (need - pensions_monthly(a, 0.0)).max(0.0)))
}

/// What the person lives on per month today: the pensions and what is taken from the assets.
pub fn need_monthly(a: &Assumptions) -> Option<f64> {
    withdrawal_monthly(a).map(|withdrawal| pensions_monthly(a, 0.0) + withdrawal)
}

/// The planned withdrawal of a whole year per asset, in proportion to the balances.
pub fn planned_withdrawals(plan: &FinancialPlan) -> Amounts {
    let a = &plan.assumptions;
    let available = sum(plan.assets.iter().filter(|x| is_spendable(x)).map(|x| x.balance));
    let share = safe_divide((withdrawal_monthly(a).unwrap_or(0.0) * 12.0).min(available), available);
    plan.assets
        .iter()
        .map(|x| (x.id.clone(), if is_spendable(x) { (x.balance * share).round() } else { 0.0 }))
        .collect()
}

/// One pot of money in the calculation.
#[derive(Clone, Copy)]
struct Pot {
    balance: f64,
    rate: f64,
    /// The rate of the first full year: `rate`, or the loss of a crash.
    first_rate: f64,
    spendable: bool,
}

struct Simulation<'a> {
    a: &'a Assumptions,
    /// Months still to come in the current year.
    months: f64,
    /// Years after the current one.
    years: i32,
}

impl Simulation<'_> {
    /// Runs all years, handing the pots at each year end to `each`; false as soon
    /// as a year is short, if `stop_when_short`.
    fn run(
        &self,
        need_monthly: f64,
        mut pots: Vec<Pot>,
        stop_when_short: bool,
        mut each: impl FnMut(i32, &[Pot], YearFlows),
    ) -> bool {
        let mut lasts = true;
        for i in 0..=self.years {
            let years = f64::from(i);
            let months = if i == 0 { self.months } else { 12.0 };
            let pensions = pensions_monthly(self.a, years) * months;
            let need = if self.a.withdrawal_stays_same {
                pensions + (need_monthly - pensions_monthly(self.a, 0.0)).max(0.0) * months
            } else {
                need_monthly * growth_factor(self.a.inflation, years) * months
            };
            let wanted = (need - pensions).max(0.0);
            let available = sum(pots.iter().filter(|p| p.spendable).map(|p| p.balance));
            let withdrawal = wanted.min(available);
            let left = 1.0 - safe_divide(withdrawal, available);
            for pot in &mut pots {
                if pot.spendable {
                    pot.balance *= left;
                }
                if i > 0 {
                    pot.balance *= 1.0 + if i == 1 { pot.first_rate } else { pot.rate };
                }
            }
            let shortfall = if wanted - withdrawal > TOLERANCE { wanted - withdrawal } else { 0.0 };
            each(i, &pots, YearFlows { need, pensions, withdrawal, shortfall });
            if shortfall > 0.0 {
                lasts = false;
                if stop_when_short {
                    break;
                }
            }
        }
        lasts
    }

    fn lasts(&self, need_monthly: f64, pots: &[Pot]) -> bool {
        self.run(need_monthly, pots.to_vec(), true, |_, _, _| {})
    }
}

/// The boundary between `inside` (where `holds`) and values above it, or below it if
/// `inside` is the larger one; always on the side where it holds.
fn bisect(mut inside: f64, mut outside: f64, holds: impl Fn(f64) -> bool) -> f64 {
    for _ in 0..100 {
        let middle = f64::midpoint(inside, outside);
        if holds(middle) {
            inside = middle
        } else {
            outside = middle
        }
        if (inside - outside).abs() < 0.001 {
            break;
        }
    }
    inside
}

/// Doubles `start` until `reached`; None if that takes too long.
fn double_until(start: f64, reached: impl Fn(f64) -> bool) -> Option<f64> {
    let mut value = start.max(1.0);
    for _ in 0..80 {
        if reached(value) {
            return Some(value);
        }
        value *= 2.0;
    }
    None
}

/// The years of retirement; None unless the plan is in retirement and has a birth year.
pub fn draw_down(plan: &FinancialPlan, as_of: CalendarDate) -> Option<Drawdown> {
    draw_down_with(plan, as_of, &|_| None)
}

/// [`draw_down`] with the losses of a crash in the first full year: the worst moment,
/// as the most money is still invested and all withdrawals are yet to come.
pub(crate) fn draw_down_with(plan: &FinancialPlan, as_of: CalendarDate, loss: LossOf) -> Option<Drawdown> {
    let a = &plan.assumptions;
    if a.phase != Phase::Retired {
        return None;
    }
    let birth_year = a.birth_year? as i32;
    let need_monthly = need_monthly(a)?;
    let pensions = pensions_monthly(a, 0.0);
    let current_year = a.current_year();
    let until_age = a.plan_until_age();
    let simulation = Simulation {
        a,
        months: f64::from(remaining_contribution_months(as_of, current_year)),
        years: (birth_year + until_age - current_year).max(0),
    };
    let payout_tax = payout_tax_today(plan);
    let after_tax = |x: &Asset| match (x.category, payout_tax) {
        (AssetCategory::Pillar3a, Some(tax)) => x.balance * tax.share_left(),
        _ => x.balance,
    };
    let pots: Vec<Pot> = plan
        .assets
        .iter()
        .map(|x| Pot {
            balance: after_tax(x),
            rate: x.expected_return,
            first_rate: loss(x).map_or(x.expected_return, |loss| -loss),
            spendable: is_spendable(x),
        })
        .collect();

    let mut history: Vec<_> = plan.history.iter().filter(|s| s.year < current_year).collect();
    history.sort_by_key(|s| s.year);
    let mut rows: Vec<DrawdownRow> = history
        .into_iter()
        .map(|snapshot| {
            let balances: Amounts = plan
                .assets
                .iter()
                .map(|x| (x.id.clone(), snapshot.balances.get(&x.id).copied().unwrap_or(0.0)))
                .collect();
            let total = sum(balances.values().copied());
            DrawdownRow {
                year: snapshot.year,
                age: snapshot.year - birth_year,
                kind: RowKind::Actual,
                balances,
                total,
                total_real: total,
                flows: None,
            }
        })
        .collect();

    let lasts = simulation.run(need_monthly, pots.clone(), false, |i, pots, flows| {
        let year = current_year + i;
        let total = sum(pots.iter().map(|p| p.balance));
        rows.push(DrawdownRow {
            year,
            age: year - birth_year,
            kind: if i == 0 { RowKind::Estimate } else { RowKind::Forecast },
            balances: plan.assets.iter().zip(pots).map(|(x, p)| (x.id.clone(), p.balance)).collect(),
            total,
            total_real: total / growth_factor(a.inflation, f64::from(i)),
            flows: Some(flows),
        });
    });
    let runs_out = rows.iter().find(|r| r.flows.is_some_and(|f| f.shortfall > 0.0)).map(|r| r.year);

    let available = sum(pots.iter().filter(|p| p.spendable).map(|p| p.balance));
    let max_monthly = double_until(need_monthly, |need| !simulation.lasts(need, &pots))
        .map_or(need_monthly, |too_much| bisect(0.0, too_much, |need| simulation.lasts(need, &pots)));
    // Not a rounding error below a need that is covered.
    let max_monthly = if lasts { max_monthly.max(need_monthly) } else { max_monthly };

    let left_at_end = |need: f64| {
        let mut left = 0.0;
        simulation.run(need, pots.clone(), false, |i, pots, _| {
            if i == simulation.years {
                left = sum(pots.iter().filter(|p| p.spendable).map(|p| p.balance))
                    / growth_factor(a.inflation, f64::from(i));
            }
        });
        left
    };
    let available_at_end = left_at_end(need_monthly);
    let keeps = |withdrawal: f64| left_at_end(pensions + withdrawal) >= available;
    let keeping_withdrawal = (available > 0.0 && keeps(0.0))
        .then(|| double_until(1.0, |withdrawal| !keeps(withdrawal)))
        .flatten()
        .map(|too_much| bisect(0.0, too_much, keeps));

    let mut lasts_until = None;
    let long = Simulation { years: simulation.years.max(birth_year + OLDEST_AGE - current_year), ..simulation };
    long.run(need_monthly, pots, true, |i, _, flows| {
        if flows.shortfall > 0.0 {
            lasts_until = Some(current_year + i);
        }
    });
    let trend = match safe_divide(available_at_end - available, available) {
        _ if runs_out.is_some() => Trend::Shrinks,
        change if change > STAYS_WITHIN => Trend::Grows,
        change if change < -STAYS_WITHIN => Trend::Shrinks,
        _ => Trend::Stays,
    };

    Some(Drawdown {
        rows,
        until_age,
        runs_out,
        runs_out_age: runs_out.map(|year| year - birth_year),
        trend,
        lasts_until,
        lasts_until_age: lasts_until.map(|year| year - birth_year),
        available_at_end,
        need_monthly,
        pensions_monthly: pensions,
        ahv_to_come: ahv_to_come(a)
            .map(|start| (start, a.ahv_monthly.unwrap_or(0.0) * AHV_PAYMENTS_PER_YEAR / 12.0))
            .filter(|(_, monthly)| *monthly > 0.0),
        withdrawal_monthly: need_monthly - pensions,
        withdrawal_stays_same: a.withdrawal_stays_same,
        max_monthly,
        keeping_withdrawal,
        available,
        payout_tax,
    })
}
