//! How many times the own wealth closes the gap that AHV and PK leave.

mod common;

use common::{assert_close, asset, test_plan};
use finanzapp_core::*;

const JANUARY: CalendarDate = CalendarDate { year: 2026, month: 1, day: 1 };

fn working(balance: f64) -> FinancialPlan {
    let mut plan = test_plan();
    plan.history.clear();
    plan.assets = vec![asset("etf", "ETF", AssetCategory::Free, balance, 0.0, 0.06)];
    plan
}

fn of(plan: &FinancialPlan) -> Option<GapCoverage> {
    validate_plan(plan).expect("valid");
    gap_coverage(plan, &evaluate_plan(plan, JANUARY).summary.pension, JANUARY)
}

/// The balance with which the wealth covers the gap `times` times.
fn balance_for(times: f64) -> f64 {
    let pension = evaluate_plan(&working(100_000.0), JANUARY).summary.pension;
    100_000.0 * times * (pension.required_monthly - pension.state_monthly) / pension.own_monthly
}

#[test]
fn compares_the_wealth_with_the_gap_and_not_with_the_need() {
    let plan = working(balance_for(2.0));
    let (pension, gap) = (evaluate_plan(&plan, JANUARY).summary.pension, of(&plan).unwrap());
    assert_eq!((gap.times, gap.is_more), (2.0, false));
    assert_close(gap.gap_monthly, pension.required_monthly - pension.state_monthly, 6);
    // Twice the gap is less than twice the need.
    assert!(pension.coverage > 1.0 && pension.coverage < 2.0);
}

#[test]
fn counts_the_runs_like_the_likelihood() {
    for times in [0.6, 1.0, 2.0, 3.0] {
        let plan = working(balance_for(times));
        let gap = of(&plan).unwrap();
        let chance = gap.chance.unwrap();
        assert_eq!(gap.times, times);
        assert_eq!(chance.once, likelihood(&plan, JANUARY).unwrap().lasts);
        assert_eq!(chance.times.partial_cmp(&chance.once), 1.0_f64.partial_cmp(&times), "{times}: {chance:?}");
    }
}

#[test]
fn is_rounded_down_and_not_more_than_five_times() {
    assert_eq!(of(&working(balance_for(1.99))).unwrap().times, 1.9);
    assert_eq!(of(&working(balance_for(0.709))).unwrap().times, 0.7);
    let gap = of(&working(balance_for(12.0))).unwrap();
    assert_eq!((gap.times, gap.is_more), (MOST_TIMES, true));
}

#[test]
fn says_nothing_without_a_gap_without_wealth_or_in_retirement() {
    let mut covered = working(100_000.0);
    covered.assumptions.ahv_monthly = Some(20_000.0);
    assert_eq!(of(&covered), None);
    assert_eq!(of(&working(0.0)), None);
    let mut retired = working(100_000.0);
    retired.assumptions.phase = Phase::Retired;
    let pension = evaluate_plan(&working(100_000.0), JANUARY).summary.pension;
    assert_eq!(gap_coverage(&retired, &pension, JANUARY), None);
}
