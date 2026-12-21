//! Living off the wealth in retirement: does it last until the planned age,
//! and how much can be spent per month at most?
//!
//! Year by year until the planned age:
//! - The need rises with inflation.
//! - AHV rises with inflation too (it is adjusted to prices and wages). The PK
//!   pension stays the same in francs, as most Pensionskassen do not adjust running
//!   pensions, so it loses purchasing power.
//! - What the pensions do not cover is taken from the assets, in proportion to their
//!   balances and at the start of the year (cautious: that money earns no return).
//! - Pensions beyond the need count as spent; they do not add to the wealth.
//! - Cash stays untouched as a reserve unless it counts for retirement.
//!
//! The current year only takes the months still to come and, like the projection
//! before retirement, adds no return.

use crate::math::{growth_factor, safe_divide, sum};
use crate::pensions::{AHV_PAYMENTS_PER_YEAR, PENSION_FUND_PAYMENTS_PER_YEAR};
use crate::plan::{Amounts, Asset, AssetCategory, Assumptions, CalendarDate, FinancialPlan, Phase};
use crate::projection::{RowKind, remaining_contribution_months};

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

#[derive(Clone, Debug, PartialEq)]
pub struct Drawdown {
    pub rows: Vec<DrawdownRow>,
    /// The age the plan reaches to.
    pub until_age: i32,
    /// The first year the money does not cover the need, if there is one.
    pub runs_out: Option<i32>,
    pub runs_out_age: Option<i32>,
    /// Needed per month.
    pub need_monthly: f64,
    /// AHV + PK per month today, averaged over the year (13 AHV pensions).
    pub pensions_monthly: f64,
    /// Taken from the assets per month today.
    pub withdrawal_monthly: f64,
    /// The most that can be spent per month, in today's money, so that it lasts until `until_age`.
    pub max_monthly: f64,
    /// `max_monthly` relative to the need.
    pub coverage: f64,
    /// Additional wealth needed today so that it lasts; 0 if it does.
    pub missing_capital: f64,
    /// Wealth that is available for spending today (without a cash reserve).
    pub available: f64,
}

/// Whether withdrawals are taken from this asset. Cash always stays as a reserve:
/// a cushion is needed in retirement too.
fn is_spendable(asset: &Asset) -> bool {
    asset.category != AssetCategory::Cash
}

/// AHV and PK in the year `years` from now, per month averaged over the year.
fn pensions_monthly(a: &Assumptions, years: f64) -> f64 {
    let ahv = a.ahv_monthly.unwrap_or(0.0) * AHV_PAYMENTS_PER_YEAR / 12.0;
    let pension_fund = a.pension_fund_monthly.unwrap_or(0.0) * PENSION_FUND_PAYMENTS_PER_YEAR / 12.0;
    ahv * growth_factor(a.inflation, years) + pension_fund
}

/// What is taken from the assets per month today.
fn withdrawal_monthly(a: &Assumptions) -> f64 {
    (a.monthly_need.unwrap_or(0.0) - pensions_monthly(a, 0.0)).max(0.0)
}

/// The planned withdrawal of a whole year per asset, in proportion to the balances.
pub fn planned_withdrawals(plan: &FinancialPlan) -> Amounts {
    let a = &plan.assumptions;
    let available = sum(plan.assets.iter().filter(|x| is_spendable(x)).map(|x| x.balance));
    let share = safe_divide((withdrawal_monthly(a) * 12.0).min(available), available);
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
    /// Share lost in a crash.
    crash_loss: f64,
    spendable: bool,
}

struct Simulation<'a> {
    a: &'a Assumptions,
    /// Months still to come in the current year.
    months: f64,
    /// Years after the current one.
    years: i32,
    /// Whether the first full year brings a crash instead of the expected return.
    crash: bool,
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
            let need = need_monthly * growth_factor(self.a.inflation, years) * months;
            let pensions = pensions_monthly(self.a, years) * months;
            let wanted = (need - pensions).max(0.0);
            let available = sum(pots.iter().filter(|p| p.spendable).map(|p| p.balance));
            let withdrawal = wanted.min(available);
            let left = 1.0 - safe_divide(withdrawal, available);
            for pot in &mut pots {
                if pot.spendable {
                    pot.balance *= left;
                }
                if i > 0 {
                    let crash = self.crash && i == 1;
                    pot.balance *= if crash { 1.0 - pot.crash_loss } else { 1.0 + pot.rate };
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
    draw_down_with(plan, as_of, false)
}

/// [`draw_down`], if `crash` with a crash in the first full year: the worst moment,
/// as the most money is still invested and all withdrawals are yet to come.
pub(crate) fn draw_down_with(plan: &FinancialPlan, as_of: CalendarDate, crash: bool) -> Option<Drawdown> {
    let a = &plan.assumptions;
    if a.phase != Phase::Retired {
        return None;
    }
    let birth_year = a.birth_year? as i32;
    let need_monthly = a.monthly_need?;
    let current_year = a.current_year();
    let until_age = a.plan_until_age();
    let simulation = Simulation {
        a,
        months: f64::from(remaining_contribution_months(as_of, current_year)),
        years: (birth_year + until_age - current_year).max(0),
        crash,
    };
    let pots: Vec<Pot> = plan
        .assets
        .iter()
        .map(|x| Pot {
            balance: x.balance,
            rate: x.expected_return,
            crash_loss: x.risk().crash_loss(),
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

    // More money would be invested like the money that is there.
    let average = |value: fn(&Pot) -> f64| {
        safe_divide(sum(pots.iter().filter(|p| p.spendable).map(|p| p.balance * value(p))), available)
    };
    let (rate, crash_loss) = (average(|p| p.rate), average(|p| p.crash_loss));
    let lasts_with = |extra: f64| {
        let mut pots = pots.clone();
        pots.push(Pot { balance: extra, rate, crash_loss, spendable: true });
        simulation.lasts(need_monthly, &pots)
    };
    let missing_capital = if lasts {
        0.0
    } else {
        double_until(need_monthly * 12.0, lasts_with).map_or(0.0, |enough| bisect(enough, 0.0, lasts_with))
    };

    Some(Drawdown {
        rows,
        until_age,
        runs_out,
        runs_out_age: runs_out.map(|year| year - birth_year),
        need_monthly,
        pensions_monthly: pensions_monthly(a, 0.0),
        withdrawal_monthly: withdrawal_monthly(a),
        max_monthly,
        coverage: safe_divide(max_monthly, need_monthly),
        missing_capital,
        available,
    })
}
