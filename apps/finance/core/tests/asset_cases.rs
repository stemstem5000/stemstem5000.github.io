mod common;

use common::{assert_close, test_plan};
use finanzapp_core::*;

const JANUARY: CalendarDate = CalendarDate { year: 2026, month: 1, day: 1 };

#[test]
fn the_assets_add_up_to_the_wealth_of_each_case() {
    let plan = test_plan();
    let assets = asset_cases(&plan, JANUARY);
    assert_eq!(assets.len(), plan.assets.len());
    for (index, case) in Scenario::CASES.into_iter().enumerate() {
        let sum: f64 = assets.iter().map(|asset| asset.at_retirement[index]).sum();
        assert_close(sum, case_summary(&plan, case, JANUARY).wealth.at_retirement_real, 4);
    }
    // Saving only, bear, base and bull: more every time for what is invested.
    let etf = assets.iter().find(|asset| asset.risk == Risk::Stocks).unwrap();
    assert!(etf.at_retirement.is_sorted_by(|a, b| a < b), "{etf:?}");
}

#[test]
fn nothing_in_retirement_or_without_money() {
    let mut plan = test_plan();
    plan.assumptions.phase = Phase::Retired;
    assert!(asset_cases(&plan, JANUARY).is_empty());
    let mut plan = test_plan();
    plan.assets[0].balance = 0.0;
    plan.assets[0].monthly_contribution = 0.0;
    assert_eq!(asset_cases(&plan, JANUARY).len(), plan.assets.len() - 1);
}
