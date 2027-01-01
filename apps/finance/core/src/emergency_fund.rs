//! The emergency fund («Notgroschen»): a fixed part of every plan, always there and
//! always called the same. Other cash assets are possible beside it.

use crate::plan::{Asset, AssetCategory, FinancialPlan};
use spaces_core::lang::tr;

pub const EMERGENCY_FUND_ID: &str = "notgroschen";
/// As stored, whatever the language, so that people sharing a plan do not rename it for each other.
pub const EMERGENCY_FUND_NAME: &str = "Notgroschen";

/// The name of an investment as shown: the emergency fund in the current language, the others as entered.
pub fn shown_name(name: &str) -> &str {
    if name.trim() == EMERGENCY_FUND_NAME { tr("Notgroschen", "Emergency fund") } else { name }
}

fn position(assets: &[Asset]) -> Option<usize> {
    let cash = |a: &Asset| a.category == AssetCategory::Cash;
    let named = |a: &Asset| a.name.trim().to_lowercase() == EMERGENCY_FUND_NAME.to_lowercase();
    // By name first: someone may have renamed the original one and added another.
    assets
        .iter()
        .position(|a| cash(a) && named(a))
        .or_else(|| assets.iter().position(|a| cash(a) && a.id.trim() == EMERGENCY_FUND_ID))
}

/// The id of the plan's emergency fund.
pub fn emergency_fund_id(plan: &FinancialPlan) -> Option<&str> {
    position(&plan.assets).map(|i| plan.assets[i].id.as_str())
}

/// The return per year of the emergency fund; 0 without one.
pub fn emergency_fund_return(assets: &[Asset]) -> f64 {
    position(assets).map_or(0.0, |i| assets[i].net_return())
}

/// The plan with its emergency fund: plans from before it was fixed get an empty one,
/// or theirs gets its name back. The amounts stay as they are.
pub fn with_emergency_fund(mut plan: FinancialPlan) -> FinancialPlan {
    if let Some(index) = position(&plan.assets) {
        plan.assets[index].name = EMERGENCY_FUND_NAME.to_owned();
        return plan;
    }
    let mut id = EMERGENCY_FUND_ID.to_owned();
    let mut n = 2;
    while plan.assets.iter().any(|a| a.id.trim() == id) {
        id = format!("{EMERGENCY_FUND_ID}-{n}");
        n += 1;
    }
    plan.assets.push(Asset {
        id,
        name: EMERGENCY_FUND_NAME.to_owned(),
        category: AssetCategory::Cash,
        balance: 0.0,
        monthly_contribution: 0.0,
        contribution_day: None,
        expected_return: 0.0,
        costs: None,
        unit_price: None,
        units: None,
        risk: None,
    });
    plan
}

/// Whether nothing has been entered yet: no income and only the empty emergency fund.
pub fn is_blank(plan: &FinancialPlan) -> bool {
    let fund = emergency_fund_id(plan);
    plan.assumptions.monthly_net_salary == 0.0
        && !plan.assumptions.is_retired()
        && plan.assets.iter().all(|a| Some(a.id.as_str()) == fund && a.balance == 0.0 && a.monthly_contribution == 0.0)
}
