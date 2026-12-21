mod common;

use common::{assert_close, asset, test_plan};
use finanzapp_core::*;

const JANUARY: CalendarDate = CalendarDate { year: 2026, month: 1 };

/// Age 70, lives off `balance` alone: 1000 a month, no inflation.
fn retired(balance: f64, rate: f64, until: f64) -> FinancialPlan {
    let mut plan = create_empty_plan(2026);
    let a = &mut plan.assumptions;
    a.phase = Phase::Retired;
    a.retirement_year = 2021.0;
    a.birth_year = Some(1956.0);
    a.monthly_need = Some(1_000.0);
    a.ahv_monthly = Some(0.0);
    a.pension_fund_monthly = Some(0.0);
    a.plan_until_age = Some(until);
    a.inflation = 0.0;
    plan.assets = vec![asset("etf", "ETF", AssetCategory::Free, balance, 0.0, rate)];
    plan
}

fn surplus(plan: &FinancialPlan, scenario: Scenario) -> f64 {
    match run_scenario(plan, scenario, JANUARY) {
        Outcome::Working { surplus_monthly, .. } => surplus_monthly,
        other => panic!("{other:?}"),
    }
}

fn max(plan: &FinancialPlan, scenario: Scenario) -> f64 {
    match run_scenario(plan, scenario, JANUARY) {
        Outcome::Retired { max_monthly, .. } => max_monthly,
        other => panic!("{other:?}"),
    }
}

#[test]
fn the_plan_itself_gives_the_figures_of_the_overview() {
    let plan = test_plan();
    let pension = evaluate_plan(&plan, JANUARY).summary.pension;
    let expected = Outcome::Working { coverage: pension.coverage, surplus_monthly: pension.surplus_monthly };
    assert_eq!(run_scenario(&plan, Scenario::Plan, JANUARY), expected);

    let plan = retired(300_000.0, 0.03, 95.0);
    let d = evaluate_plan(&plan, JANUARY).drawdown.unwrap();
    let expected =
        Outcome::Retired { runs_out_age: d.runs_out_age, until_age: d.until_age, max_monthly: d.max_monthly };
    assert_eq!(run_scenario(&plan, Scenario::Plan, JANUARY), expected);
}

#[test]
fn every_scenario_is_worse_than_the_plan() {
    let mut pensioner = retired(300_000.0, 0.05, 95.0);
    pensioner.assumptions.pension_fund_monthly = Some(500.0);
    for scenario in [Scenario::LowerReturn, Scenario::HigherInflation, Scenario::Crash] {
        assert!(surplus(&test_plan(), scenario) < surplus(&test_plan(), Scenario::Plan), "{scenario:?}");
        assert!(max(&pensioner, scenario) < max(&pensioner, Scenario::Plan), "{scenario:?}");
    }
}

#[test]
fn in_retirement_the_crash_hits_the_first_full_year() {
    // 2026: 12'000 spent, 60'000 left. 2027: 12'000 spent, then 48'000 lose 40 %: 28'800,
    // enough for 2028 and 2029 but not for 2030 (without return).
    let mut plan = retired(72_000.0, 0.0, 74.0);
    plan.assets[0].risk = Some(Risk::Stocks);
    assert!(run_scenario(&plan, Scenario::Plan, JANUARY).is_enough());
    let crash = run_scenario(&plan, Scenario::Crash, JANUARY);
    assert!(matches!(crash, Outcome::Retired { runs_out_age: Some(74), .. }), "{crash:?}");
}

/// Someone who works, with a need of 1000 and only this wealth.
fn worker(retirement_year: f64) -> FinancialPlan {
    let mut plan = create_empty_plan(2026);
    let a = &mut plan.assumptions;
    a.retirement_year = retirement_year;
    a.monthly_net_salary = 1_250.0;
    a.ahv_monthly = Some(0.0);
    a.pension_fund_monthly = Some(0.0);
    a.inflation = 0.0;
    a.withdrawal_rate = 0.04;
    plan.assets = vec![asset("etf", "ETF", AssetCategory::Free, 300_000.0, 0.0, 0.05)];
    plan
}

#[test]
fn in_working_life_the_crash_hits_the_last_year_before_retirement() {
    // 2027 grows by 5 %, 2028 loses 40 %.
    let own = 300_000.0 * 1.05 * 0.6 * 0.04 / 12.0;
    assert_close(surplus(&worker(2029.0), Scenario::Crash), own - 1_000.0, 6);
    // Retirement next year: only the current year is left.
    let own = 300_000.0 * 0.6 * 0.04 / 12.0;
    assert_close(surplus(&worker(2027.0), Scenario::Crash), own - 1_000.0, 6);
}

#[test]
fn a_crash_leaves_accounts_alone() {
    let mut plan = worker(2040.0);
    plan.assets[0].risk = Some(Risk::Account);
    // Only the return of the last year is missing.
    let own = 300_000.0 * 1.05f64.powi(12) * 0.04 / 12.0;
    assert_close(surplus(&plan, Scenario::Crash), own - 1_000.0, 4);
}

#[test]
fn lower_returns_stop_at_zero_and_keep_planned_losses() {
    let mut plan = worker(2029.0);
    let at = |plan: &mut FinancialPlan, rate: f64| {
        plan.assets[0].expected_return = rate;
        surplus(plan, Scenario::LowerReturn)
    };
    assert_close(at(&mut plan, 0.01), 0.0, 6);
    let planned_loss = at(&mut plan, -0.01);
    assert_close(planned_loss, surplus(&plan, Scenario::Plan), 6);
}

#[test]
fn risk_is_estimated_until_it_is_chosen() {
    let mut a = asset("x", "X", AssetCategory::Free, 0.0, 0.0, 0.06);
    assert_eq!(a.risk(), Risk::Stocks);
    a.expected_return = 0.03;
    assert_eq!(a.risk(), Risk::Mixed);
    a.expected_return = 0.01;
    assert_eq!(a.risk(), Risk::Account);
    a.risk = Some(Risk::Speculative);
    assert_eq!(a.risk(), Risk::Speculative);
    let cash = asset("y", "Y", AssetCategory::Cash, 0.0, 0.0, 0.06);
    assert_eq!(cash.risk(), Risk::Account);
}

#[test]
fn risk_is_only_in_the_file_once_it_is_chosen() {
    let mut a = asset("x", "X", AssetCategory::Free, 0.0, 0.0, 0.06);
    let old = serde_json::to_value(&a).unwrap();
    assert!(old.get("risk").is_none());
    assert_eq!(serde_json::from_value::<Asset>(old).unwrap().risk, None);
    a.risk = Some(Risk::Speculative);
    let new = serde_json::to_value(&a).unwrap();
    assert_eq!(new["risk"], "speculative");
    assert_eq!(serde_json::from_value::<Asset>(new).unwrap(), a);
}

#[test]
fn merging_keeps_a_risk_chosen_elsewhere() {
    let base = test_plan();
    let (mut mine, mut theirs) = (base.clone(), base.clone());
    mine.assets[1].balance = 16_000.0;
    theirs.assets[1].risk = Some(Risk::Speculative);
    let merged = finanzapp_core::merge::merge_plans(&base, &mine, &theirs);
    assert_eq!((merged.assets[1].balance, merged.assets[1].risk), (16_000.0, Some(Risk::Speculative)));
}
