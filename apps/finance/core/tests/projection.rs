mod common;

use common::{assert_close, asset, snapshot};
use finanzapp_core::*;

fn simple_plan() -> FinancialPlan {
    FinancialPlan {
        assumptions: Assumptions {
            current_year: 2026.0,
            retirement_year: 2029.0,
            monthly_net_salary: 5000.0,
            salary_payments_per_year: 12.0,
            withdrawal_rate: 0.04,
            inflation: 0.0,
            state_pension_replacement_rate: 0.5,
            target_replacement_rate: 0.8,
        },
        assets: vec![
            asset("a", "A", AssetCategory::Free, 1000.0, 100.0, 0.1),
            asset("cash", "Notgroschen", AssetCategory::Cash, 1000.0, 0.0, 0.0),
        ],
        history: vec![],
    }
}

/// December 2026: one contribution month left.
const AS_OF: CalendarDate = CalendarDate { year: 2026, month: 12 };

#[test]
fn remaining_months_count_the_running_month() {
    assert_eq!(remaining_contribution_months(CalendarDate::new(2026, 1), 2026), 12);
    assert_eq!(remaining_contribution_months(CalendarDate::new(2026, 11), 2026), 2);
    assert_eq!(remaining_contribution_months(CalendarDate::new(2026, 12), 2026), 1);
}

#[test]
fn remaining_months_outside_the_current_year() {
    assert_eq!(remaining_contribution_months(CalendarDate::new(2025, 6), 2026), 12);
    assert_eq!(remaining_contribution_months(CalendarDate::new(2027, 6), 2026), 0);
}

#[test]
fn starts_at_the_current_year_and_ends_before_retirement() {
    let projection = evaluate_plan(&simple_plan(), AS_OF).projection;
    let rows: Vec<_> = projection.rows.iter().map(|r| (r.year, r.kind)).collect();
    assert_eq!(rows, vec![(2026, RowKind::Estimate), (2027, RowKind::Forecast), (2028, RowKind::Forecast)]);
}

#[test]
fn compounds_and_adds_annual_contributions() {
    let projection = evaluate_plan(&simple_plan(), AS_OF).projection;
    let balances: Vec<f64> = projection.rows.iter().map(|r| r.balances["a"]).collect();
    assert_eq!(balances[0], 1100.0);
    assert_close(balances[1], 1100.0 * 1.1 + 1200.0, 10);
    assert_close(balances[2], (1100.0 * 1.1 + 1200.0) * 1.1 + 1200.0, 10);
    assert_close(projection.target_wealth, balances[2] + 1000.0, 10);
}

#[test]
fn passes_all_integrity_checks() {
    let checks = evaluate_plan(&simple_plan(), AS_OF).checks;
    let failed: Vec<_> = checks.iter().filter(|c| c.kind == CheckKind::Integrity && !c.passed).collect();
    assert!(failed.is_empty(), "{failed:?}");
}

#[test]
fn treats_assets_missing_in_a_snapshot_as_zero() {
    let mut plan = simple_plan();
    plan.history = vec![snapshot(2025, &[], &[])];
    let row = &evaluate_plan(&plan, AS_OF).projection.rows[0];
    assert_eq!(row.balances, common::amounts(&[("a", 0.0), ("cash", 0.0)]));
}

#[test]
fn reports_an_unmet_pension_goal() {
    let mut plan = simple_plan();
    plan.assumptions.state_pension_replacement_rate = 0.0;
    let checks = evaluate_plan(&plan, AS_OF).checks;
    assert!(!checks.iter().find(|c| c.id == "pension-gap-closed").unwrap().passed);
}

#[test]
fn empty_plan_evaluates_to_zero_and_passes_all_checks() {
    let evaluation = evaluate_plan(&create_empty_plan(2026), CalendarDate::new(2026, 11));
    assert_eq!(evaluation.projection.rows.len(), 30);
    assert_eq!(evaluation.projection.target_wealth, 0.0);
    assert_eq!(evaluation.summary.wealth.current, 0.0);
    assert_eq!(evaluation.summary.savings.rate, 0.0);
    assert!(evaluation.checks.iter().all(|c| c.passed));
}

#[test]
fn separates_invested_assets_from_the_cash_reserve() {
    let mut plan = simple_plan();
    plan.assets.push(asset("p", "3a", AssetCategory::Pillar3a, 500.0, 0.0, 0.0));
    let wealth = evaluate_plan(&plan, AS_OF).summary.wealth;
    assert_eq!(wealth.current, 2500.0); // 1'000 + 500 + cash 1'000
    assert_eq!(wealth.current_invested, 1500.0);
    assert_eq!(wealth.current_excluding_pillar3a, 2000.0);
    assert_eq!(wealth.current_free_invested, 1000.0);
}

fn with_state_pension(rate: f64) -> FinancialPlan {
    let mut plan = simple_plan();
    plan.assumptions.state_pension_replacement_rate = rate;
    plan
}

#[test]
fn reports_the_missing_capital_that_would_close_the_gap() {
    let pension = evaluate_plan(&with_state_pension(0.0), AS_OF).summary.pension;
    assert!(!pension.gap_closed);
    // the monthly gap, as a yearly amount, divided by the withdrawal rate
    assert_close(pension.missing_capital_real, -pension.surplus_monthly * 12.0 / 0.04, 6);
}

#[test]
fn has_no_missing_capital_when_the_gap_is_closed() {
    let pension = evaluate_plan(&with_state_pension(1.0), AS_OF).summary.pension;
    assert!(pension.gap_closed);
    assert_eq!(pension.missing_capital_real, 0.0);
    assert_eq!(pension.extra_monthly_saving, None);
    assert!(pension.coverage >= 1.0);
}

#[test]
fn the_extra_monthly_saving_closes_the_gap() {
    let mut plan = with_state_pension(0.0);
    let pension = evaluate_plan(&plan, AS_OF).summary.pension;
    assert_close(pension.coverage, pension.total_monthly / pension.required_monthly, 9);
    assert_eq!(pension.saving_return, 0.1); // the only invested asset
    let extra = pension.extra_monthly_saving.expect("a gap with years left");
    plan.assets[0].monthly_contribution += extra;
    // Saving the extra amount from next year on covers the need exactly; this year's
    // remaining month comes on top (large here: a gap of 3 years' savings is huge).
    let closed = evaluate_plan(&plan, AS_OF).summary.pension;
    assert!(closed.gap_closed);
    let this_year = extra * 1.1f64.powi(2) * 0.04 / 12.0;
    assert_close(closed.surplus_monthly, this_year, 6);
}

#[test]
fn projects_unit_prices_to_retirement() {
    let summary = evaluate_plan(&common::test_plan(), CalendarDate::new(2026, 12)).summary;
    let krypto = summary.assets.iter().find(|a| a.asset_id == "krypto").unwrap();
    assert_close(krypto.unit_price_at_retirement.unwrap(), 80_000.0 * 1.1f64.powi(30), 6);
    assert_eq!(summary.assets[0].unit_price_at_retirement, None);
}
