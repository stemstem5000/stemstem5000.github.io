//! Three-way merge of plans edited on two devices at once.

use finanzapp_core::merge::merge_plans;
use finanzapp_core::{FinancialPlan, add_asset, create_empty_plan, validate_plan};

fn base() -> FinancialPlan {
    let mut plan = create_empty_plan(2026);
    plan.assets.clear();
    add_asset(&mut plan);
    plan.assets[0].name = "Säule 3a".into();
    plan.assets[0].id = "asset-1".into();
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
    // Both got the same id, as in versions before December 2026.
    mine.assets[1].id = "asset-2".into();
    mine.history[0].balances.insert("asset-2".into(), 300.0);
    let mut theirs = base.clone();
    add_asset(&mut theirs);
    theirs.assets[1].name = "Konto".into();
    theirs.assets[1].id = "asset-2".into();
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

#[test]
fn removing_an_asset_and_adding_a_year_at_the_same_time_leaves_a_valid_plan() {
    use finanzapp_core::{
        add_asset, add_past_year, create_empty_plan, merge::merge_plans, remove_asset, validate_plan,
    };
    let mut base = create_empty_plan(2026);
    add_asset(&mut base);
    let id = base.assets.last().unwrap().id.clone();
    let (mut removed, mut added) = (base.clone(), base.clone());
    remove_asset(&mut removed, &id);
    add_past_year(&mut added);
    for (mine, theirs) in [(&removed, &added), (&added, &removed)] {
        let merged = merge_plans(&base, mine, theirs);
        assert_eq!(merged.history.len(), 1);
        assert!(validate_plan(&merged).is_ok());
    }
}

#[test]
fn a_number_still_being_typed_does_not_drop_what_others_changed() {
    use finanzapp_core::{create_empty_plan, merge::merge_plans};
    let base = create_empty_plan(2026);
    let (mut mine, mut theirs) = (base.clone(), base.clone());
    mine.assumptions.inflation = f64::NAN;
    mine.assumptions.withdrawal_rate = 0.03;
    theirs.assumptions.monthly_net_salary = 7777.0;
    let merged = merge_plans(&base, &mine, &theirs).assumptions;
    assert_eq!((merged.monthly_net_salary, merged.withdrawal_rate), (7777.0, 0.03));
}

#[test]
fn a_new_asset_never_mixes_with_one_deleted_just_before() {
    use finanzapp_core::{merge::merge_plans, remove_asset};
    let mut base = create_empty_plan(2026);
    add_asset(&mut base);
    let deleted = base.assets.last().unwrap().id.clone();
    let mut mine = base.clone();
    remove_asset(&mut mine, &deleted);
    add_asset(&mut mine);
    let added = mine.assets.last().unwrap().id.clone();
    mine.assets.last_mut().unwrap().name = "Bitcoin".into();
    // Meanwhile someone still works on the deleted one.
    let mut theirs = base.clone();
    theirs.assets.last_mut().unwrap().balance = 9000.0;

    let merged = merge_plans(&base, &mine, &theirs);
    let asset = merged.assets.iter().find(|a| a.id == added).unwrap();
    assert_eq!((asset.name.as_str(), asset.balance), ("Bitcoin", 0.0));
}
