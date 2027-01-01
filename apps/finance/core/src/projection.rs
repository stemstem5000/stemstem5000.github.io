//! Year-by-year wealth projection.
//!
//! - `Actual`:   past years, taken from recorded year-end snapshots
//! - `Estimate`: the current year, balance plus the contributions still to come
//! - `Forecast`: future years, previous balance compounded plus annual contributions

use spaces_core::lang::tr;
use std::collections::HashMap;

use crate::emergency_fund::emergency_fund_id;
use crate::math::{growth_factor, safe_divide, sum};
use crate::plan::{Amounts, Asset, AssetCategory, CalendarDate, FinancialPlan};
use crate::wealth_tax::YearlyTax;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RowKind {
    Actual,
    Estimate,
    Forecast,
}

impl RowKind {
    pub fn key(self) -> &'static str {
        match self {
            RowKind::Actual => "actual",
            RowKind::Estimate => "estimate",
            RowKind::Forecast => "forecast",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            RowKind::Actual => tr("Ist", "Actual"),
            RowKind::Estimate => tr("Schätzung", "Estimate"),
            RowKind::Forecast => tr("Prognose", "Forecast"),
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct ProjectionRow {
    pub year: i32,
    pub kind: RowKind,
    /// Year-end balance per asset id.
    pub balances: Amounts,
    /// All invested assets (pillar 3a and free, without cash).
    pub invested: f64,
    /// Invested assets outside pillar 3a (Säule 3b).
    pub invested_free: f64,
    /// Cash assets such as the emergency fund.
    pub cash: f64,
    pub total: f64,
    /// Paid into the emergency fund on top of the contributions, so that it keeps up with inflation.
    pub top_up: f64,
    /// Paid out of the wealth at the end of the year, if the plan does that.
    pub wealth_tax: f64,
    /// Years until the last projected year (retirement year − 1).
    pub years_to_retirement: i32,
    /// This year's balance per asset grown to retirement without further contributions.
    pub value_at_retirement: Amounts,
    pub value_at_retirement_nominal: f64,
    /// Change of `total` vs. previous year (first row: the total itself).
    pub total_change: f64,
    /// Planned annual contributions and `top_up` relative to `total_change` (first row: 1).
    pub contribution_share_of_change: f64,
    /// Change of `value_at_retirement_nominal` vs. previous year (first row: the value itself).
    pub retirement_value_change: f64,
    /// value_at_retirement_nominal / target wealth.
    pub goal_progress: f64,
    /// This year's contribution to the target wealth, as share of the target.
    pub goal_share: f64,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Projection {
    pub rows: Vec<ProjectionRow>,
    /// Total wealth at the end of the last year before retirement.
    pub target_wealth: f64,
}

/// What is left of an asset's balance after a year, as a factor, in a year that is not as
/// expected; None: it is.
pub(crate) type GrowthOf<'a> = &'a dyn Fn(&Asset, i32) -> Option<f64>;

struct BalanceRow {
    year: i32,
    kind: RowKind,
    balances: Amounts,
    top_up: f64,
    wealth_tax: f64,
    /// Which assets paid the tax, and the share of them that is left.
    after_tax: Option<(AssetCategory, f64)>,
}

/// Months with contributions still outstanding in the current year, including the running month.
pub fn remaining_contribution_months(as_of: CalendarDate, current_year: i32) -> u32 {
    use std::cmp::Ordering::*;
    match as_of.year.cmp(&current_year) {
        Less => 12,
        Greater => 0,
        Equal => 13 - as_of.month,
    }
}

/// How many of this year's monthly contributions to `asset` are still outstanding. With a known
/// day, this month's counts as paid in from that day on; without one, it is outstanding all month.
pub fn remaining_contributions(asset: &Asset, as_of: CalendarDate, current_year: i32) -> u32 {
    let months = remaining_contribution_months(as_of, current_year);
    let is_paid = as_of.year == current_year
        && asset
            .contribution_day
            .is_some_and(|day| f64::from(as_of.day) >= day.min(f64::from(days_in_month(as_of.year, as_of.month))));
    months - u32::from(is_paid)
}

pub(crate) fn days_in_month(year: i32, month: u32) -> u32 {
    match month {
        2 if year % 4 == 0 && (year % 100 != 0 || year % 400 == 0) => 29,
        2 => 28,
        4 | 6 | 9 | 11 => 30,
        _ => 31,
    }
}

pub fn annual_contribution(asset: &Asset) -> f64 {
    asset.monthly_contribution * 12.0
}

pub fn total_annual_contribution(assets: &[Asset]) -> f64 {
    sum(assets.iter().map(annual_contribution))
}

/// Factor on the contributions of `year`: 1 unless they rise with inflation,
/// then the inflation since the current year.
pub fn contribution_indexation(plan: &FinancialPlan, year: i32) -> f64 {
    let a = &plan.assumptions;
    if a.contributions_grow_with_inflation && year > a.current_year() {
        growth_factor(a.inflation, f64::from(year - a.current_year()))
    } else {
        1.0
    }
}

/// Whether an asset is the emergency fund that is to keep up with inflation.
pub(crate) fn tops_up_fund(plan: &FinancialPlan, asset: &Asset) -> bool {
    plan.assumptions.emergency_fund_grows_with_inflation && Some(asset.id.as_str()) == emergency_fund_id(plan)
}

fn balances_from(assets: &[Asset], value_of: impl Fn(&Asset) -> f64) -> Amounts {
    assets.iter().map(|asset| (asset.id.clone(), value_of(asset))).collect()
}

fn build_balance_rows(plan: &FinancialPlan, as_of: CalendarDate, unexpected: GrowthOf) -> Vec<BalanceRow> {
    let assets = &plan.assets;
    let current_year = plan.assumptions.current_year();
    let retirement_year = plan.assumptions.retirement_year();

    // What is left after the year of an asset's balance at its start.
    let growth = |a: &Asset, year: i32| {
        unexpected(a, year).unwrap_or(if year == current_year { 1.0 } else { 1.0 + a.net_return() })
    };

    let mut history: Vec<_> = plan.history.iter().filter(|s| s.year < current_year).collect();
    history.sort_by_key(|s| s.year);
    let mut rows: Vec<BalanceRow> = history
        .into_iter()
        .map(|snapshot| BalanceRow {
            year: snapshot.year,
            kind: RowKind::Actual,
            balances: balances_from(assets, |a| snapshot.balances.get(&a.id).copied().unwrap_or(0.0)),
            top_up: 0.0,
            wealth_tax: 0.0,
            after_tax: None,
        })
        .collect();

    let outstanding = |a: &Asset| f64::from(remaining_contributions(a, as_of, current_year)) * a.monthly_contribution;
    rows.push(BalanceRow {
        year: current_year,
        kind: RowKind::Estimate,
        balances: balances_from(assets, |a| a.balance * growth(a, current_year) + outstanding(a)),
        top_up: 0.0,
        wealth_tax: 0.0,
        after_tax: None,
    });

    let fund = plan.assets.iter().find(|a| tops_up_fund(plan, a));
    let yearly_tax = YearlyTax::of(plan);

    for year in current_year + 1..retirement_year {
        let previous = &rows.last().expect("at least the estimate row").balances;
        let indexation = contribution_indexation(plan, year);
        let mut balances =
            balances_from(assets, |a| previous[&a.id] * growth(a, year) + annual_contribution(a) * indexation);
        // What the interest does not bring is paid in; nothing is taken out if it brings more.
        let top_up =
            fund.map_or(0.0, |a| (previous[&a.id] * (1.0 + plan.assumptions.inflation - growth(a, year))).max(0.0));
        if let Some(a) = fund {
            balances[&a.id] += top_up;
        }
        let (mut wealth_tax, mut after_tax) = (0.0, None);
        if let Some(yearly_tax) = &yearly_tax {
            let (tax, payer, left) = yearly_tax.on(assets.iter().map(|a| balances[&a.id]), year - current_year);
            assets.iter().filter(|a| a.category == payer).for_each(|a| balances[&a.id] *= left);
            (wealth_tax, after_tax) = (tax, Some((payer, left)));
        }
        rows.push(BalanceRow { year, kind: RowKind::Forecast, balances, top_up, wealth_tax, after_tax });
    }
    rows
}

pub fn project_wealth(plan: &FinancialPlan, as_of: CalendarDate) -> Projection {
    project_wealth_with(plan, as_of, &|_, _| None)
}

/// [`project_wealth`] with some years that are not as expected, like a crash.
pub(crate) fn project_wealth_with(plan: &FinancialPlan, as_of: CalendarDate, unexpected: GrowthOf) -> Projection {
    let assets = &plan.assets;
    let a = &plan.assumptions;
    let last_year = a.retirement_year() - 1;
    let expected_return: HashMap<&str, f64> = assets.iter().map(|x| (x.id.as_str(), x.net_return())).collect();
    let ids_where = |category: AssetCategory| -> Vec<&str> {
        assets.iter().filter(|x| x.category == category).map(|x| x.id.as_str()).collect()
    };
    let free_ids = ids_where(AssetCategory::Free);
    let cash_ids = ids_where(AssetCategory::Cash);
    let planned_contribution = total_annual_contribution(assets);

    let balance_rows = build_balance_rows(plan, as_of, unexpected);
    // What the taxes of the years after a row leave of an asset.
    let left_after = |id: &str, year: i32| {
        let category = assets.iter().find(|x| x.id == id).map(|x| x.category);
        let taxed = balance_rows.iter().filter(|r| r.year > year).filter_map(|r| r.after_tax);
        taxed.filter(|(payer, _)| Some(*payer) == category).map(|(_, left)| left).product::<f64>()
    };
    let target_wealth = sum(balance_rows.last().expect("at least one row").balances.values().copied());

    let mut rows: Vec<ProjectionRow> = Vec::with_capacity(balance_rows.len());
    for BalanceRow { year, kind, balances, top_up, wealth_tax, .. } in &balance_rows {
        let (year, kind, top_up, wealth_tax) = (*year, *kind, *top_up, *wealth_tax);
        let years_to_retirement = last_year - year;
        let total = sum(balances.values().copied());
        let cash = sum(cash_ids.iter().map(|id| balances[*id]));
        let value_at_retirement: Amounts = balances
            .iter()
            .map(|(id, balance)| {
                let factor = growth_factor(expected_return[id.as_str()], f64::from(years_to_retirement));
                (id.clone(), balance * factor * left_after(id, year))
            })
            .collect();
        let value_at_retirement_nominal = sum(value_at_retirement.values().copied());
        let (total_change, retirement_value_change, contribution_share_of_change) = match rows.last() {
            None => (total, value_at_retirement_nominal, 1.0),
            Some(previous) => {
                let change = total - previous.total;
                (
                    change,
                    value_at_retirement_nominal - previous.value_at_retirement_nominal,
                    safe_divide(planned_contribution * contribution_indexation(plan, year) + top_up, change),
                )
            }
        };

        rows.push(ProjectionRow {
            year,
            kind,
            invested: total - cash,
            invested_free: sum(free_ids.iter().map(|id| balances[*id])),
            cash,
            total,
            top_up,
            wealth_tax,
            years_to_retirement,
            value_at_retirement,
            value_at_retirement_nominal,
            total_change,
            contribution_share_of_change,
            retirement_value_change,
            goal_progress: safe_divide(value_at_retirement_nominal, target_wealth),
            goal_share: safe_divide(retirement_value_change, target_wealth),
            balances: balances.clone(),
        });
    }

    Projection { rows, target_wealth }
}

/// Where the change of the wealth in a year comes from.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct YearGrowth {
    pub year: i32,
    pub kind: RowKind,
    /// Paid in: as recorded for past years, as planned from the current year on.
    pub savings: f64,
    /// The rest of the change: what the assets earned or lost, after the tax on wealth if it is
    /// paid out of them.
    pub returns: f64,
}

impl YearGrowth {
    /// The savings as a share of the growth; None in a year without growth or with a loss.
    pub fn savings_share(&self) -> Option<f64> {
        let change = self.savings + self.returns;
        (change > 0.0 && self.returns >= 0.0).then_some(self.savings / change)
    }
}

/// The growth of every projected year whose previous year is known.
pub fn yearly_growth(plan: &FinancialPlan, projection: &Projection) -> Vec<YearGrowth> {
    let recorded = |year: i32| {
        let snapshot = plan.history.iter().find(|s| s.year == year);
        sum(plan.assets.iter().map(|a| snapshot.and_then(|s| s.contributions.get(&a.id)).copied().unwrap_or(0.0)))
    };
    let planned = total_annual_contribution(&plan.assets);
    projection
        .rows
        .windows(2)
        .filter(|pair| pair[1].year == pair[0].year + 1)
        .map(|pair| {
            let row = &pair[1];
            let savings = match row.kind {
                RowKind::Actual => recorded(row.year),
                RowKind::Estimate | RowKind::Forecast => planned * contribution_indexation(plan, row.year) + row.top_up,
            };
            YearGrowth { year: row.year, kind: row.kind, savings, returns: row.total_change - savings }
        })
        .collect()
}

/// The first forecast year from which on the returns always bring more than the savings.
pub fn returns_lead_from(growth: &[YearGrowth]) -> Option<i32> {
    growth.iter().rev().take_while(|g| g.kind == RowKind::Forecast && g.returns > g.savings).last().map(|g| g.year)
}

/// The year from which on `share` of the goal is reached without paying in any more.
/// Counts from the current year: what was reached before may have been lost again.
pub fn goal_reached_in(projection: &Projection, share: f64) -> Option<i32> {
    projection.rows.iter().find(|r| r.kind != RowKind::Actual && r.goal_progress >= share).map(|r| r.year)
}

/// The year halfway between the current one and the last before retirement, if there is one between them.
pub fn halfway_year(projection: &Projection) -> Option<i32> {
    let now = projection.rows.iter().find(|r| r.kind == RowKind::Estimate)?.year;
    let last = projection.rows.last()?.year;
    (last - now >= 2).then(|| now + (last - now) / 2)
}

/// The years after a quarter and after three quarters of the time between the current year and the
/// last before retirement, if each lies apart from those two and from [`halfway_year`].
pub fn quarter_years(projection: &Projection) -> Option<(i32, i32)> {
    let now = projection.rows.iter().find(|r| r.kind == RowKind::Estimate)?.year;
    let last = projection.rows.last()?.year;
    (last - now >= 4).then(|| (now + (last - now) / 4, now + (last - now) * 3 / 4))
}

/// The round sums on the way up and the position of the first total to reach each: 100'000,
/// 250'000, 500'000, 1 million and so on. What the first total already holds has no known year.
pub fn wealth_milestones(totals: &[f64]) -> Vec<(f64, usize)> {
    let Some(&first) = totals.first() else { return Vec::new() };
    let highest = totals.iter().copied().fold(first, f64::max);
    (5..12)
        .flat_map(|power| [1.0, 2.5, 5.0].map(|m| m * 10f64.powi(power)))
        .take_while(|sum| *sum <= highest)
        .filter(|sum| *sum > first)
        .filter_map(|sum| Some((sum, totals.iter().position(|t| *t >= sum)?)))
        .collect()
}
