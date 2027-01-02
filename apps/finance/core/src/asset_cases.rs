//! What each asset of the plan is worth at retirement in every one of the cases.

use crate::plan::{AssetCategory, CalendarDate, FinancialPlan};
use crate::projection::project_wealth;
use crate::scenarios::{Scenario, plan_under};
use crate::summary::summarize_plan;

/// An asset at retirement, in francs of that year and before the tax on the pillar 3a.
#[derive(Clone, Debug, PartialEq)]
pub struct AssetCases {
    pub name: String,
    pub category: AssetCategory,
    /// The expected return after the costs.
    pub net_return: f64,
    /// In the order of [`Scenario::CASES`].
    pub at_retirement: [f64; Scenario::CASES.len()],
}

/// How much more than with saving only there is in every one of the cases, as a fraction;
/// negative: less. None where nothing is saved to compare with.
pub fn more_than_saving(at_retirement: [f64; Scenario::CASES.len()]) -> [Option<f64>; Scenario::CASES.len()] {
    // Saving only is the first of the cases.
    let saved = at_retirement[0];
    at_retirement.map(|amount| (saved >= 1.0).then(|| amount / saved - 1.0))
}

/// For every asset of a (validated) plan that has money. The sums are the wealth at retirement
/// of the cases. Empty in retirement, where the withdrawals come from all assets together.
pub fn asset_cases(plan: &FinancialPlan, as_of: CalendarDate) -> Vec<AssetCases> {
    if plan.assumptions.is_retired() {
        return Vec::new();
    }
    let ends = Scenario::CASES.map(|case| {
        let plan = plan_under(plan, case);
        summarize_plan(&plan, &project_wealth(&plan, as_of)).assets
    });
    let assets = plan.assets.iter().enumerate().map(|(index, asset)| AssetCases {
        name: asset.name.clone(),
        category: asset.category,
        net_return: asset.net_return(),
        at_retirement: std::array::from_fn(|case| ends[case][index].value_at_retirement),
    });
    assets.filter(|asset| asset.at_retirement.iter().any(|amount| *amount >= 1.0)).collect()
}
