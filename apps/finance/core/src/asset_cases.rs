//! What each asset of the plan is worth at retirement in every one of the cases.

use crate::math::growth_factor;
use crate::plan::{CalendarDate, FinancialPlan, Risk};
use crate::projection::project_wealth;
use crate::scenarios::{Scenario, plan_under};
use crate::summary::summarize_plan;

/// An asset at retirement, in today's money and before the tax on the pillar 3a.
#[derive(Clone, Debug, PartialEq)]
pub struct AssetCases {
    pub name: String,
    pub risk: Risk,
    /// The expected return after the costs.
    pub net_return: f64,
    /// In the order of [`Scenario::CASES`].
    pub at_retirement: [f64; Scenario::CASES.len()],
}

/// For every asset of a (validated) plan that has money. The sums are the wealth at retirement
/// of the cases. Empty in retirement, where the withdrawals come from all assets together.
pub fn asset_cases(plan: &FinancialPlan, as_of: CalendarDate) -> Vec<AssetCases> {
    if plan.assumptions.is_retired() {
        return Vec::new();
    }
    let a = &plan.assumptions;
    let prices = growth_factor(a.inflation, f64::from(a.retirement_year() - a.current_year()));
    let ends = Scenario::CASES.map(|case| {
        let plan = plan_under(plan, case);
        summarize_plan(&plan, &project_wealth(&plan, as_of)).assets
    });
    let assets = plan.assets.iter().enumerate().map(|(index, asset)| AssetCases {
        name: asset.name.clone(),
        risk: asset.risk(),
        net_return: asset.net_return(),
        at_retirement: std::array::from_fn(|case| ends[case][index].value_at_retirement / prices),
    });
    assets.filter(|asset| asset.at_retirement.iter().any(|amount| *amount >= 1.0)).collect()
}
