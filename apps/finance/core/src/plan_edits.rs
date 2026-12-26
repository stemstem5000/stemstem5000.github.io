//! Edit operations on a plan. They keep cross-references consistent
//! (e.g. removing an asset also removes it from all snapshots).

use crate::drawdown::{pensions_monthly, planned_withdrawals, withdrawal_monthly};
use crate::emergency_fund::{emergency_fund_id, with_emergency_fund};
use crate::pensions::{average_monthly_salary, estimated_ahv_monthly, estimated_pension_fund_monthly};
use crate::plan::{Amounts, Asset, AssetCategory, Assumptions, CalendarDate, FinancialPlan, Phase, YearEndSnapshot};
use crate::validation::is_contribution_day;
use crate::wizard::DEFAULT_RETIREMENT_AGE;

/// Common starting values for the general assumptions; users adjust them.
pub const DEFAULT_WITHDRAWAL_RATE: f64 = 0.04;
/// Cautious: Swiss prices rose by 0.6 % a year over the 30 years to 2025, 1.15 % over 40.
pub const DEFAULT_INFLATION: f64 = 0.015;
pub const DEFAULT_TARGET_REPLACEMENT_RATE: f64 = 0.8;

/// Default horizon for a new plan until the user enters a retirement year.
const DEFAULT_YEARS_TO_RETIREMENT: i32 = 30;

/// A new plan without any personal data: only an empty emergency fund, no history, all amounts zero.
/// Only general assumptions (rates, salary count) carry common default values.
pub fn create_empty_plan(current_year: i32) -> FinancialPlan {
    with_emergency_fund(FinancialPlan {
        assumptions: Assumptions {
            current_year: f64::from(current_year),
            retirement_year: f64::from(current_year + DEFAULT_YEARS_TO_RETIREMENT),
            retirement_year_assumed: true,
            monthly_net_salary: 0.0,
            salary_payments_per_year: 12.0,
            withdrawal_rate: DEFAULT_WITHDRAWAL_RATE,
            inflation: DEFAULT_INFLATION,
            ahv_monthly: None,
            pension_fund_monthly: None,
            without_pension_fund: false,
            full_career: false,
            contributions_grow_with_inflation: false,
            emergency_fund_grows_with_inflation: false,
            target_replacement_rate: DEFAULT_TARGET_REPLACEMENT_RATE,
            phase: Phase::Working,
            birth_year: None,
            monthly_withdrawal: None,
            withdrawal_stays_same: false,
            ahv_starts_later: false,
            canton: None,
            pillar3a_payout_years: None,
            monthly_need: None,
            plan_until_age: None,
        },
        assets: Vec::new(),
        history: Vec::new(),
    })
}

/// Sets the birth year; an assumed retirement year follows it.
pub fn set_birth_year(a: &mut Assumptions, birth_year: Option<f64>) {
    a.birth_year = birth_year;
    if a.retirement_year_assumed {
        assume_retirement_year(a);
    }
}

/// Sets a chosen retirement year, or with None goes back to the assumed one.
pub fn set_retirement_year(a: &mut Assumptions, year: Option<f64>) {
    a.retirement_year_assumed = year.is_none();
    match year {
        Some(year) => a.retirement_year = year,
        None => assume_retirement_year(a),
    }
}

/// Retirement at the usual age. A birth year still being typed changes nothing; without
/// one the horizon of a new plan applies.
fn assume_retirement_year(a: &mut Assumptions) {
    match a.birth_year {
        Some(year) if year.fract() == 0.0 && (1900.0..=a.current_year).contains(&year) => {
            a.retirement_year = year + f64::from(DEFAULT_RETIREMENT_AGE);
        }
        Some(_) => {}
        None => a.retirement_year = a.current_year + f64::from(DEFAULT_YEARS_TO_RETIREMENT),
    }
}

/// Switches the plan to retirement. The inputs of working life stay for a way back;
/// withdrawal and pensions start with what the plan expected so far, unless entered already.
pub fn retire(plan: &mut FinancialPlan) {
    // A field left empty would be hidden from now on, and its fault with it.
    let defaults = create_empty_plan(plan.assumptions.current_year()).assumptions;
    let a = &mut plan.assumptions;
    let or = |value: &mut f64, default: f64| {
        if !value.is_finite() {
            *value = default;
        }
    };
    or(&mut a.retirement_year, defaults.retirement_year);
    or(&mut a.monthly_net_salary, defaults.monthly_net_salary);
    or(&mut a.withdrawal_rate, defaults.withdrawal_rate);
    or(&mut a.target_replacement_rate, defaults.target_replacement_rate);
    for asset in &mut plan.assets {
        or(&mut asset.monthly_contribution, 0.0);
        asset.contribution_day = asset.contribution_day.filter(|day| is_contribution_day(*day));
    }
    // Before 65 the AHV is still to come.
    a.ahv_starts_later = a.ahv_start_year().is_some_and(|start| start > a.current_year());
    if a.monthly_net_salary > 0.0 {
        let need = (average_monthly_salary(a) * a.target_replacement_rate).round();
        // Who stops earlier than planned gets the lower PK pension of today's age.
        let today = Assumptions { retirement_year: a.retirement_year.min(a.current_year), ..a.clone() };
        let (ahv, pension_fund) = (estimated_ahv_monthly(a).round(), estimated_pension_fund_monthly(&today).round());
        a.ahv_monthly.get_or_insert(ahv);
        a.pension_fund_monthly.get_or_insert(pension_fund);
        if withdrawal_monthly(a).is_none() {
            a.monthly_withdrawal = Some((need - pensions_monthly(a, 0.0)).max(0.0).round());
        }
    }
    a.phase = Phase::Retired;
}

/// Back to working life, e.g. after switching by mistake; nothing entered is lost.
pub fn resume_work(plan: &mut FinancialPlan) {
    plan.assumptions.phase = Phase::Working;
}

/// The retirement year if a plan of working life has reached it, so it should
/// switch to retirement. Years far in the past are typing in progress.
pub fn retirement_reached(plan: &FinancialPlan, today: CalendarDate) -> Option<i32> {
    let a = &plan.assumptions;
    let year = a.retirement_year();
    let now = a.current_year().max(today.year);
    (!a.is_retired() && a.retirement_year.fract() == 0.0 && (now - 60..=now).contains(&year)).then_some(year)
}

pub fn asset_mut<'a>(plan: &'a mut FinancialPlan, id: &str) -> Option<&'a mut Asset> {
    plan.assets.iter_mut().find(|asset| asset.id == id)
}

fn next_asset_id(plan: &FinancialPlan) -> String {
    let mut n = plan.assets.len() + 1;
    while plan.assets.iter().any(|asset| asset.id == format!("asset-{n}")) {
        n += 1;
    }
    format!("asset-{n}")
}

pub fn add_asset(plan: &mut FinancialPlan) {
    let id = next_asset_id(plan);
    plan.assets.push(Asset {
        id,
        name: "Neue Anlage".to_owned(),
        category: AssetCategory::Free,
        balance: 0.0,
        monthly_contribution: 0.0,
        contribution_day: None,
        expected_return: 0.05,
        unit_price: None,
        risk: None,
    });
}

/// Removes an asset with its recorded values; the emergency fund always stays.
pub fn remove_asset(plan: &mut FinancialPlan, id: &str) {
    if emergency_fund_id(plan) == Some(id) {
        return;
    }
    plan.assets.retain(|asset| asset.id != id);
    for snapshot in &mut plan.history {
        snapshot.balances.shift_remove(id);
        snapshot.contributions.shift_remove(id);
    }
}

fn snapshot_mut(plan: &mut FinancialPlan, year: i32) -> Option<&mut YearEndSnapshot> {
    plan.history.iter_mut().find(|s| s.year == year)
}

pub fn set_snapshot_balance(plan: &mut FinancialPlan, year: i32, asset_id: &str, value: f64) {
    if let Some(snapshot) = snapshot_mut(plan, year) {
        snapshot.balances.insert(asset_id.to_owned(), value);
    }
}

pub fn set_snapshot_contribution(plan: &mut FinancialPlan, year: i32, asset_id: &str, value: f64) {
    if let Some(snapshot) = snapshot_mut(plan, year) {
        snapshot.contributions.insert(asset_id.to_owned(), value);
    }
}

fn per_asset(plan: &FinancialPlan, value_of: impl Fn(&Asset) -> f64) -> Amounts {
    plan.assets.iter().map(|asset| (asset.id.clone(), value_of(asset))).collect()
}

/// The year a new past snapshot gets: the one before the oldest recorded year.
pub fn next_past_year(plan: &FinancialPlan) -> i32 {
    let oldest = plan.history.iter().map(|s| s.year).min();
    let current = plan.assumptions.current_year();
    oldest.map_or(current, |year| year.min(current)) - 1
}

/// Adds the next earlier year with all balances and contributions at zero, in chronological order.
pub fn add_past_year(plan: &mut FinancialPlan) {
    let snapshot = YearEndSnapshot {
        year: next_past_year(plan),
        balances: per_asset(plan, |_| 0.0),
        contributions: per_asset(plan, |_| 0.0),
    };
    plan.history.push(snapshot);
    plan.history.sort_by_key(|s| s.year);
}

pub fn remove_snapshot(plan: &mut FinancialPlan, year: i32) {
    plan.history.retain(|s| s.year != year);
}

/// What the plan pays in over a full year per asset; in retirement the planned
/// withdrawals, negative.
pub fn planned_contributions(plan: &FinancialPlan) -> Amounts {
    if plan.assumptions.is_retired() {
        let withdrawals = planned_withdrawals(plan);
        per_asset(plan, |asset| 0.0 - withdrawals[&asset.id])
    } else {
        per_asset(plan, |asset| asset.monthly_contribution * 12.0)
    }
}

/// Starting values for closing the current year, for the user to correct: the
/// values already recorded for that year if any, else the current balances and
/// the planned savings of the year (in retirement: the planned withdrawals, negative).
pub fn year_end_proposal(plan: &FinancialPlan) -> YearEndSnapshot {
    let year = plan.assumptions.current_year();
    let recorded = plan.history.iter().find(|s| s.year == year);
    let planned = planned_contributions(plan);
    let value = |amounts: Option<&Amounts>, asset: &Asset, fallback: f64| {
        amounts.and_then(|a| a.get(&asset.id).copied()).unwrap_or(fallback)
    };
    YearEndSnapshot {
        year,
        balances: per_asset(plan, |asset| value(recorded.map(|s| &s.balances), asset, asset.balance)),
        contributions: per_asset(plan, |asset| value(recorded.map(|s| &s.contributions), asset, planned[&asset.id])),
    }
}

/// Year-end closing with the actual values the user entered: records them for
/// the current year, takes the year-end balances as the new current balances
/// and moves the plan to the next year.
pub fn close_year_with(plan: &mut FinancialPlan, actual: &YearEndSnapshot) {
    let current_year = plan.assumptions.current_year();
    let snapshot = YearEndSnapshot {
        year: current_year,
        balances: per_asset(plan, |asset| actual.balances.get(&asset.id).copied().unwrap_or(asset.balance)),
        contributions: per_asset(plan, |asset| actual.contributions.get(&asset.id).copied().unwrap_or(0.0)),
    };
    for asset in &mut plan.assets {
        asset.balance = snapshot.balances[&asset.id];
    }
    plan.assumptions.current_year = f64::from(current_year + 1);
    plan.history.retain(|s| s.year != current_year);
    plan.history.push(snapshot);
    plan.history.sort_by_key(|s| s.year);
}

/// Year-end closing without corrections: the proposal as it is.
pub fn close_year(plan: &mut FinancialPlan) {
    let proposal = year_end_proposal(plan);
    close_year_with(plan, &proposal);
}

/// Whether the plan's year is over, so it should be closed before planning on.
pub fn year_is_over(plan: &FinancialPlan, today: CalendarDate) -> bool {
    plan.assumptions.current_year() < today.year
}

/// The plan's year if it is time to close it: from its last day on. A plan
/// without any balance, just begun on that day, has nothing to close yet.
pub fn year_to_close(plan: &FinancialPlan, today: CalendarDate) -> Option<i32> {
    let year = plan.assumptions.current_year();
    let ends_today = year == today.year && today.is_last_of_year() && plan.assets.iter().any(|a| a.balance != 0.0);
    (year_is_over(plan, today) || ends_today).then_some(year)
}
