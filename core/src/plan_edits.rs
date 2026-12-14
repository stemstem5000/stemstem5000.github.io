//! Edit operations on a plan. They keep cross-references consistent
//! (e.g. removing an asset also removes it from all snapshots).

use crate::plan::{Amounts, Asset, AssetCategory, Assumptions, FinancialPlan, YearEndSnapshot};

/// Common starting values for the general assumptions; users adjust them.
pub const DEFAULT_WITHDRAWAL_RATE: f64 = 0.04;
pub const DEFAULT_INFLATION: f64 = 0.02;
pub const DEFAULT_STATE_PENSION_REPLACEMENT_RATE: f64 = 0.6;
pub const DEFAULT_TARGET_REPLACEMENT_RATE: f64 = 0.8;

/// Default horizon for a new plan until the user enters a retirement year.
const DEFAULT_YEARS_TO_RETIREMENT: i32 = 30;

/// A new plan without any personal data: no assets, no history, all amounts zero.
/// Only general assumptions (rates, salary count) carry common default values.
pub fn create_empty_plan(current_year: i32) -> FinancialPlan {
    FinancialPlan {
        assumptions: Assumptions {
            current_year: f64::from(current_year),
            retirement_year: f64::from(current_year + DEFAULT_YEARS_TO_RETIREMENT),
            monthly_net_salary: 0.0,
            salary_payments_per_year: 12.0,
            withdrawal_rate: DEFAULT_WITHDRAWAL_RATE,
            inflation: DEFAULT_INFLATION,
            state_pension_replacement_rate: DEFAULT_STATE_PENSION_REPLACEMENT_RATE,
            target_replacement_rate: DEFAULT_TARGET_REPLACEMENT_RATE,
        },
        assets: Vec::new(),
        history: Vec::new(),
    }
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
        expected_return: 0.05,
        unit_price: None,
    });
}

pub fn remove_asset(plan: &mut FinancialPlan, id: &str) {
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

/// Year-end closing: records the current balances as actual values of the
/// current year and moves the plan to the next year. Contributions are
/// prefilled with the planned savings of the year and can be corrected.
pub fn close_year(plan: &mut FinancialPlan) {
    let current_year = plan.assumptions.current_year();
    let snapshot = YearEndSnapshot {
        year: current_year,
        balances: per_asset(plan, |asset| asset.balance),
        contributions: per_asset(plan, |asset| asset.monthly_contribution * 12.0),
    };
    plan.assumptions.current_year = f64::from(current_year + 1);
    plan.history.retain(|s| s.year != current_year);
    plan.history.push(snapshot);
    plan.history.sort_by_key(|s| s.year);
}
