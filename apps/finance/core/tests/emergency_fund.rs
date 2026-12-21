mod common;

use common::{asset, snapshot, test_plan};
use finanzapp_core::*;

fn plan_with(assets: Vec<Asset>) -> FinancialPlan {
    FinancialPlan { assets, history: vec![], ..test_plan() }
}

#[test]
fn a_new_plan_has_an_empty_one_and_is_blank() {
    let plan = create_empty_plan(2026);
    assert_eq!(plan.assets, vec![asset("notgroschen", "Notgroschen", AssetCategory::Cash, 0.0, 0.0, 0.0)]);
    assert!(is_blank(&plan));
    let mut started = plan.clone();
    started.assets[0].balance = 1.0;
    assert!(!is_blank(&started));
    let mut started = plan;
    add_asset(&mut started);
    assert!(!is_blank(&started));
}

#[test]
fn plans_without_one_get_it_and_keep_everything_else() {
    let old = plan_with(vec![asset("etf", "ETF", AssetCategory::Free, 10.0, 1.0, 0.05)]);
    let plan = validate_plan(&old).unwrap();
    assert_eq!(plan.assets[0], old.assets[0]);
    assert_eq!(emergency_fund_id(&plan), Some("notgroschen"));
    assert_eq!(plan.assets[1].balance, 0.0);
    // Once there, nothing changes any more.
    assert_eq!(validate_plan(&plan).unwrap(), plan);
}

#[test]
fn a_renamed_one_gets_its_name_back_and_keeps_its_amounts() {
    let mut old = plan_with(vec![asset("notgroschen", "Reserve", AssetCategory::Cash, 900.0, 5.0, 0.01)]);
    old.history = vec![snapshot(2025, &[("notgroschen", 800.0)], &[])];
    let plan = validate_plan(&old).unwrap();
    assert_eq!(plan.assets, vec![asset("notgroschen", "Notgroschen", AssetCategory::Cash, 900.0, 5.0, 0.01)]);
    assert_eq!(plan.history, old.history);
}

#[test]
fn one_added_by_hand_is_recognised_by_its_name() {
    let plan = plan_with(vec![
        asset("notgroschen", "Sparkonto", AssetCategory::Cash, 1.0, 0.0, 0.0),
        asset("asset-1", " notgroschen ", AssetCategory::Cash, 2.0, 0.0, 0.0),
    ]);
    let plan = validate_plan(&plan).unwrap();
    assert_eq!(emergency_fund_id(&plan), Some("asset-1"));
    assert_eq!(plan.assets.iter().map(|a| a.name.as_str()).collect::<Vec<_>>(), vec!["Sparkonto", "Notgroschen"]);
}

#[test]
fn another_kind_of_asset_with_its_id_stays_what_it_is() {
    let plan = plan_with(vec![asset("notgroschen", "Aktien", AssetCategory::Free, 1.0, 0.0, 0.05)]);
    let plan = validate_plan(&plan).unwrap();
    assert_eq!(plan.assets[0].name, "Aktien");
    assert_eq!(emergency_fund_id(&plan), Some("notgroschen-2"));
}

#[test]
fn it_cannot_be_removed() {
    let mut plan = test_plan();
    remove_asset(&mut plan, "notgroschen");
    assert_eq!(plan, test_plan());
}
