//! Actual returns from the recorded history.
//!
//! A year's return uses the Modified Dietz method: contributions count towards the
//! capital for the share of the year they were invested:
//!
//!   rate = (end − start − contributions) / (start + contributions × share)
//!
//! They are assumed to flow in evenly over the year, so the share is one half. If the
//! day of the month they are paid in is known, it is a bit more early in the month
//! (54 % on the 1st) and a bit less late in it.
//!
//! The start balance is the previous year's end balance, so a year can only be
//! evaluated if the year before it is recorded as well.
//!
//! The current year comes last, up to today: the balances of the plan are its end, and
//! what was paid in is estimated from the planned savings.

use crate::math::sum;
use crate::plan::{Amounts, Asset, CalendarDate, FinancialPlan, YearEndSnapshot};
use crate::plan_edits::planned_contributions;
use crate::projection::{days_in_month, remaining_contribution_months, remaining_contributions};

#[derive(Clone, Debug, PartialEq)]
pub struct YearResult {
    pub year: i32,
    pub start: f64,
    pub end: f64,
    pub contributions: f64,
    /// Investment gain in CHF: end − start − contributions.
    pub gain: f64,
    /// None if no capital was invested during the year.
    pub rate: Option<f64>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct PerformanceSummary {
    /// Evaluated years, oldest first; also the current one, if it is.
    pub years: Vec<YearResult>,
    pub total_contributions: f64,
    pub total_gain: f64,
    /// Geometric mean of the rates of full years; None without any rate.
    pub average_rate: Option<f64>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct AssetPerformance {
    pub asset_id: String,
    pub name: String,
    pub expected_return: f64,
    pub summary: PerformanceSummary,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Performance {
    /// Years that can be evaluated (previous year recorded), oldest first.
    pub evaluated_years: Vec<i32>,
    /// The last of them if it is still running: its figures are up to today.
    pub running_year: Option<i32>,
    pub assets: Vec<AssetPerformance>,
    /// All assets together.
    pub total: PerformanceSummary,
}

#[derive(Clone, Copy)]
struct Flows {
    start: f64,
    end: f64,
    contributions: f64,
    /// The contributions, each for the share of the year it was invested.
    invested: f64,
}

fn year_result(year: i32, Flows { start, end, contributions, invested }: Flows) -> YearResult {
    let gain = end - start - contributions;
    let capital = start + invested;
    YearResult { year, start, end, contributions, gain, rate: (capital > 0.0).then_some(gain / capital) }
}

/// Annualized rate from yearly rates (time-weighted, geometrically linked).
pub fn average_rate(rates: &[Option<f64>]) -> Option<f64> {
    let known: Vec<f64> = rates.iter().flatten().copied().collect();
    if known.is_empty() {
        return None;
    }
    let growth: f64 = known.iter().map(|rate| 1.0 + rate).product();
    Some(growth.powf(1.0 / known.len() as f64) - 1.0)
}

fn summarize(years: Vec<YearResult>, running_year: Option<i32>) -> PerformanceSummary {
    let full_years = years.iter().filter(|y| Some(y.year) != running_year);
    PerformanceSummary {
        total_contributions: sum(years.iter().map(|y| y.contributions)),
        total_gain: sum(years.iter().map(|y| y.gain)),
        average_rate: average_rate(&full_years.map(|y| y.rate).collect::<Vec<_>>()),
        years,
    }
}

/// Pairs of consecutive recorded years: (previous year, year).
fn consecutive_pairs(history: &[YearEndSnapshot]) -> Vec<(&YearEndSnapshot, &YearEndSnapshot)> {
    let mut sorted: Vec<&YearEndSnapshot> = history.iter().collect();
    sorted.sort_by_key(|s| s.year);
    sorted.windows(2).filter(|w| w[1].year == w[0].year + 1).map(|w| (w[0], w[1])).collect()
}

/// The part of the year that has passed at the beginning of a day; 0 on January 1st.
fn year_fraction(year: i32, month: u32, day: f64) -> f64 {
    let days = f64::from(days_in_month(year, month));
    (f64::from(month - 1) + (day.min(days) - 1.0) / days) / 12.0
}

/// The average share of the year (up to `until`, if it is still running) that the monthly
/// contributions paid in so far were invested; one half if their day is unknown.
fn invested_share(day: Option<f64>, year: i32, until: Option<CalendarDate>) -> f64 {
    let end = until.map_or(1.0, |d| year_fraction(year, d.month, f64::from(d.day)));
    let Some(day) = day.filter(|_| end > 0.0) else { return 0.5 };
    let shares: Vec<f64> =
        (1..=12).map(|month| (end - year_fraction(year, month, day)) / end).filter(|share| *share >= 0.0).collect();
    if shares.is_empty() { 0.5 } else { sum(shares.iter().copied()) / shares.len() as f64 }
}

fn flows_of(
    asset: &Asset,
    previous: &YearEndSnapshot,
    current: &YearEndSnapshot,
    until: Option<CalendarDate>,
) -> Flows {
    let value = |amounts: &Amounts| amounts.get(&asset.id).copied().unwrap_or(0.0);
    let contributions = value(&current.contributions);
    Flows {
        start: value(&previous.balances),
        end: value(&current.balances),
        contributions,
        invested: contributions * invested_share(asset.contribution_day, current.year, until),
    }
}

/// The current year so far as if it ended today; None if last year is not recorded or
/// nothing has changed since. A balance that still is the one of the year end has not
/// been updated: then nothing counts as paid in, or the savings would look like a loss.
fn running_year(plan: &FinancialPlan, as_of: CalendarDate) -> Option<YearEndSnapshot> {
    let year = plan.assumptions.current_year();
    let previous = plan.history.iter().find(|s| s.year == year - 1)?;
    if as_of.year < year || plan.history.iter().any(|s| s.year == year) {
        return None;
    }
    let is_updated = |id: &str, balance: f64| balance != previous.balances.get(id).copied().unwrap_or(0.0);
    if !plan.assets.iter().any(|a| is_updated(&a.id, a.balance)) {
        return None;
    }
    // What is outstanding in the projection is not paid in yet. The day only is about savings.
    let retired = plan.assumptions.is_retired();
    let passed = |a: &Asset| {
        let outstanding =
            if retired { remaining_contribution_months(as_of, year) } else { remaining_contributions(a, as_of, year) };
        f64::from(12 - outstanding) / 12.0
    };
    let planned = planned_contributions(plan);
    let contributions: Amounts = plan
        .assets
        .iter()
        .map(|a| (a.id.clone(), if is_updated(&a.id, a.balance) { planned[&a.id] * passed(a) } else { 0.0 }))
        .collect();
    let balances = plan.assets.iter().map(|a| (a.id.clone(), a.balance)).collect();
    Some(YearEndSnapshot { year, balances, contributions })
}

pub fn compute_performance(plan: &FinancialPlan, as_of: CalendarDate) -> Performance {
    let running = running_year(plan, as_of);
    let running_year = running.as_ref().map(|s| s.year);
    let history: Vec<YearEndSnapshot> = plan.history.iter().cloned().chain(running).collect();
    let pairs = consecutive_pairs(&history);
    // A year that is over but not closed yet counts as a whole one.
    let until = |year: i32| (Some(year) == running_year && as_of.year == year).then_some(as_of);

    let assets = plan
        .assets
        .iter()
        .map(|asset| AssetPerformance {
            asset_id: asset.id.clone(),
            name: asset.name.clone(),
            expected_return: asset.expected_return,
            summary: summarize(
                pairs
                    .iter()
                    .map(|(prev, cur)| year_result(cur.year, flows_of(asset, prev, cur, until(cur.year))))
                    .collect(),
                running_year,
            ),
        })
        .collect();

    let total_years = pairs
        .iter()
        .map(|(prev, cur)| {
            let flows: Vec<Flows> = plan.assets.iter().map(|a| flows_of(a, prev, cur, until(cur.year))).collect();
            year_result(
                cur.year,
                Flows {
                    start: sum(flows.iter().map(|f| f.start)),
                    end: sum(flows.iter().map(|f| f.end)),
                    contributions: sum(flows.iter().map(|f| f.contributions)),
                    invested: sum(flows.iter().map(|f| f.invested)),
                },
            )
        })
        .collect();

    Performance {
        evaluated_years: pairs.iter().map(|(_, cur)| cur.year).collect(),
        running_year,
        assets,
        total: summarize(total_years, running_year),
    }
}
