//! Three-way merge of plans edited on two devices at once.

use finanzapp_core::merge::merge_plans;
use finanzapp_core::{FinancialPlan, add_asset, create_empty_plan, validate_plan};

fn base() -> FinancialPlan {
    let mut plan = create_empty_plan(2026);
    plan.assets.clear();
    add_asset(&mut plan);
    plan.assets[0].name = "Säule 3a".into();
    plan.history.push(finanzapp_core::YearEndSnapshot {
        year: 2025,
        balances: [("asset-1".to_owned(), 1000.0)].into_iter().collect(),
        contributions: Default::default(),
    });
    plan
}

#[test]
fn takes_changes_to_different_fields_from_both_sides() {
    let base = base();
    let mut mine = base.clone();
    mine.assumptions.monthly_net_salary = 7000.0;
    let mut theirs = base.clone();
    theirs.assumptions.inflation = 0.03;
    theirs.assets[0].balance = 500.0;

    let merged = merge_plans(&base, &mine, &theirs);
    assert_eq!(merged.assumptions.monthly_net_salary, 7000.0);
    assert_eq!(merged.assumptions.inflation, 0.03);
    assert_eq!(merged.assets[0].balance, 500.0);
}

#[test]
fn mine_wins_when_both_change_the_same_value() {
    let base = base();
    let mut mine = base.clone();
    mine.assets[0].name = "Meins".into();
    let mut theirs = base.clone();
    theirs.assets[0].name = "Deins".into();
    assert_eq!(merge_plans(&base, &mine, &theirs).assets[0].name, "Meins");
}

#[test]
fn keeps_assets_both_added_and_their_history() {
    let base = base();
    let mut mine = base.clone();
    add_asset(&mut mine);
    mine.assets[1].name = "Bitcoin".into();
    mine.history[0].balances.insert("asset-2".into(), 300.0);
    let mut theirs = base.clone();
    add_asset(&mut theirs);
    theirs.assets[1].name = "Konto".into();
    theirs.history[0].balances.insert("asset-2".into(), 50.0);

    let merged = merge_plans(&base, &mine, &theirs);
    let names: Vec<_> = merged.assets.iter().map(|a| (a.id.as_str(), a.name.as_str())).collect();
    assert_eq!(names, [("asset-1", "Säule 3a"), ("asset-2", "Konto"), ("asset-3", "Bitcoin")]);
    assert_eq!(merged.history[0].balances.get("asset-2"), Some(&50.0));
    assert_eq!(merged.history[0].balances.get("asset-3"), Some(&300.0));
    assert!(validate_plan(&merged).is_ok());
}

#[test]
fn a_removal_on_one_side_stays_removed() {
    let base = base();
    let mut mine = base.clone();
    mine.assets.clear();
    mine.history[0].balances.clear();
    let mut theirs = base.clone();
    theirs.assumptions.inflation = 0.01;

    let merged = merge_plans(&base, &mine, &theirs);
    assert!(merged.assets.is_empty());
    assert!(merged.history[0].balances.is_empty());
    assert_eq!(merged.assumptions.inflation, 0.01);
}

#[test]
fn past_years_added_on_both_sides_are_kept_in_order() {
    let base = base();
    let mut mine = base.clone();
    mine.history.insert(
        0,
        finanzapp_core::YearEndSnapshot { year: 2023, balances: Default::default(), contributions: Default::default() },
    );
    let mut theirs = base.clone();
    theirs.history.insert(
        0,
        finanzapp_core::YearEndSnapshot { year: 2024, balances: Default::default(), contributions: Default::default() },
    );
    let years: Vec<_> = merge_plans(&base, &mine, &theirs).history.iter().map(|s| s.year).collect();
    assert_eq!(years, [2023, 2024, 2025]);
}
