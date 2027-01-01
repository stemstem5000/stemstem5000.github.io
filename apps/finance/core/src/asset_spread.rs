//! What the ups and downs mean for each asset of the plan: its balance and contributions through
//! all courses of the markets, next to the base case with the same return every year.

use crate::likelihood::{Change, Range, Simulation};
use crate::plan::{Asset, AssetCategory, CalendarDate, FinancialPlan, Risk};

/// An asset at retirement, in today's money and before the tax on the pillar 3a.
#[derive(Clone, Debug, PartialEq)]
pub struct AssetSpread {
    pub name: String,
    pub risk: Risk,
    /// The expected return after the costs.
    pub net_return: f64,
    /// With the expected return every year.
    pub base: f64,
    pub range: Range,
}

/// For every asset of a (validated) plan that fluctuates and has money. Empty in retirement,
/// where the withdrawals come from all of them together, and where there is no likelihood.
pub fn asset_spreads(plan: &FinancialPlan, as_of: CalendarDate) -> Vec<AssetSpread> {
    if plan.assumptions.is_retired() {
        return Vec::new();
    }
    plan.assets.iter().filter(|a| a.risk().volatility() > 0.0).filter_map(|a| spread_of(plan, a, as_of)).collect()
}

fn spread_of(plan: &FinancialPlan, asset: &Asset, as_of: CalendarDate) -> Option<AssetSpread> {
    let with = |risk| {
        let mut alone = plan.clone();
        // Free, so that nothing depends on whether it can be spent.
        alone.assets = vec![Asset { risk: Some(risk), category: AssetCategory::Free, ..asset.clone() }];
        Simulation::of(&alone, as_of, &|_, _| None, Change::Nothing)
    };
    // Without ups and downs every run is the base case.
    let base = *with(Risk::Account)?.totals.first()?;
    let range = with(asset.risk())?.likelihood().at_retirement?;
    Some(AssetSpread { name: asset.name.clone(), risk: asset.risk(), net_return: asset.net_return(), base, range })
}
