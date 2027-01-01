mod common;

use common::{snapshot, test_plan};
use finanzapp_core::*;
use serde_json::json;

fn with_changes(change: impl FnOnce(&mut FinancialPlan)) -> FinancialPlan {
    let mut plan = test_plan();
    change(&mut plan);
    plan
}

fn issue_paths(plan: &FinancialPlan) -> Vec<String> {
    match validate_plan(plan) {
        Ok(_) => vec![],
        Err(issues) => issues.into_iter().map(|i| i.path).collect(),
    }
}

#[test]
fn accepts_the_seed_plan() {
    assert_eq!(validate_plan(&test_plan()), Ok(test_plan()));
}

#[test]
fn rejects_non_objects() {
    assert!(validate_plan_value(json!(null)).is_err());
    assert!(validate_plan_value(json!("plan")).is_err());
}

#[test]
fn requires_retirement_after_the_current_year() {
    let plan = with_changes(|p| p.assumptions.retirement_year = p.assumptions.current_year);
    assert!(issue_paths(&plan).contains(&"assumptions.retirementYear".to_owned()));
}

#[test]
fn rejects_negative_balances_and_contributions() {
    let plan = with_changes(|p| {
        p.assets[0].balance = -1.0;
        p.assets[1].monthly_contribution = -5.0;
    });
    assert_eq!(issue_paths(&plan), vec!["assets.0.balance", "assets.1.monthlyContribution"]);
}

#[test]
fn rejects_duplicate_asset_ids() {
    let plan = with_changes(|p| p.assets[1].id = p.assets[0].id.clone());
    assert!(issue_paths(&plan).contains(&"assets.1.id".to_owned()));
}

#[test]
fn accepts_an_empty_plan_without_assets_and_salary() {
    assert!(validate_plan(&create_empty_plan(2026)).is_ok());
}

#[test]
fn rejects_history_in_the_current_year_or_later_and_duplicate_years() {
    let plan = with_changes(|p| p.history.extend([snapshot(2026, &[], &[]), snapshot(2025, &[], &[])]));
    assert_eq!(issue_paths(&plan), vec!["history.2.year", "history.3.year"]);
}

#[test]
fn accepts_snapshots_without_contributions_from_older_files() {
    let mut raw = serde_json::to_value(test_plan()).unwrap();
    raw["history"] = json!([{ "year": 2025, "balances": { "3a": 1 } }]);
    let plan = validate_plan_value(raw).unwrap();
    assert!(plan.history[0].contributions.is_empty());
}

#[test]
fn accepts_withdrawals_as_negative_contributions() {
    assert!(
        validate_plan(&with_changes(|p| {
            p.history[0].contributions.insert("etf".into(), -500.0);
        }))
        .is_ok()
    );
}

#[test]
fn rejects_contributions_for_unknown_assets() {
    let plan = with_changes(|p| {
        p.history[0].contributions.insert("gold".into(), 1.0);
    });
    assert!(issue_paths(&plan).contains(&"history.0.contributions.gold".to_owned()));
}

#[test]
fn rejects_history_referencing_unknown_assets() {
    let plan = with_changes(|p| {
        p.history[0].balances.insert("gold".into(), 100.0);
    });
    assert!(issue_paths(&plan).contains(&"history.0.balances.gold".to_owned()));
}

#[test]
fn rejects_non_finite_numbers() {
    let plan = with_changes(|p| p.assets[0].expected_return = f64::NAN);
    assert!(issue_paths(&plan).contains(&"assets.0.expectedReturn".to_owned()));
}

#[test]
fn rejects_fractional_years_and_salary_counts() {
    let plan = with_changes(|p| {
        p.assumptions.current_year = 2026.5;
        p.assumptions.salary_payments_per_year = 15.0;
    });
    assert_eq!(issue_paths(&plan), vec!["assumptions.currentYear", "assumptions.salaryPaymentsPerYear"]);
}

#[test]
fn trims_names_and_rejects_empty_ones() {
    let plan = with_changes(|p| p.assets[1].name = "  ETF ".into());
    assert_eq!(validate_plan(&plan).unwrap().assets[1].name, "ETF");
    let empty = with_changes(|p| p.assets[1].name = "   ".into());
    assert_eq!(issue_paths(&empty), vec!["assets.1.name"]);
}

#[test]
fn reports_the_path_of_wrong_types() {
    let mut raw = serde_json::to_value(test_plan()).unwrap();
    raw["assets"][2]["balance"] = json!("viel");
    let issues = validate_plan_value(raw).unwrap_err();
    assert_eq!(issues[0].path, "assets.2.balance");
}

#[test]
fn describe_path_names_fields_like_the_form() {
    let plan = test_plan();
    assert_eq!(describe_path(&plan, "assumptions.inflation"), "Inflation");
    assert_eq!(describe_path(&plan, "assets.1.balance"), "ETF – Stand heute");
    assert_eq!(describe_path(&plan, "history.0.contributions.etf"), "Historie 2024, ETF – Eingezahlt");
    assert_eq!(describe_path(&plan, "history.1.balances.3a"), "Historie 2025, Säule 3a – Stand Ende Jahr");
    assert_eq!(describe_path(&plan, "history.1.year"), "Historie 2025 – Jahr");
    assert_eq!(describe_path(&plan, "irgendwas.anderes"), "irgendwas.anderes");
}

#[test]
fn describe_path_numbers_assets_without_a_name() {
    let mut plan = test_plan();
    plan.assets[2].name = "  ".to_owned();
    assert_eq!(describe_path(&plan, "assets.2.name"), "Anlage 3 – Name");
    assert_eq!(
        describe_path(&plan, "history.0.balances.unbekannt"),
        "Historie 2024, Anlage «unbekannt» – Stand Ende Jahr"
    );
}

#[test]
fn the_contribution_day_is_a_day_of_the_month_or_missing() {
    let issues = |day| issue_paths(&with_changes(|p| p.assets[0].contribution_day = day));
    for day in [None, Some(1.0), Some(31.0)] {
        assert!(issues(day).is_empty(), "{day:?}");
    }
    for day in [0.0, 32.0, 2.5, f64::NAN] {
        assert_eq!(issues(Some(day)), vec!["assets.0.contributionDay"], "{day}");
    }
}

#[test]
fn a_draft_with_empty_fields_reads_back_as_unfinished() {
    let mut plan = test_plan();
    plan.assumptions.monthly_net_salary = f64::NAN;
    plan.assets[0].balance = f64::NAN;
    plan.assets[0].name = "Umbenannt".into();
    let stored = serde_json::to_value(&plan).unwrap();
    let read: finanzapp_core::FinancialPlan = serde_json::from_value(stored.clone()).expect("the draft is kept");
    assert!(read.assumptions.monthly_net_salary.is_nan() && read.assets[0].balance.is_nan());
    assert_eq!(read.assets[0].name, "Umbenannt");
    // It is still no valid plan, and the message is at the field.
    let issues = validate_plan_value(stored).unwrap_err();
    assert!(issues.iter().any(|i| i.path == "assets.0.balance"), "{issues:?}");
}

#[test]
fn the_costs_are_a_small_share_or_missing() {
    let issues = |costs| issue_paths(&with_changes(|p| p.assets[0].costs = costs));
    for costs in [None, Some(0.0), Some(0.0022), Some(0.1)] {
        assert!(issues(costs).is_empty(), "{costs:?}");
    }
    for costs in [-0.001, 0.2, f64::NAN] {
        assert_eq!(issues(Some(costs)), vec!["assets.0.costs"], "{costs}");
    }
}
