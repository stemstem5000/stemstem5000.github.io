//! Moving a part into bonds before and in retirement.

mod common;

use common::{asset, test_plan};
use finanzapp_core::*;

const JANUARY: CalendarDate = CalendarDate { year: 2026, month: 1, day: 1 };

fn retired(withdrawal: f64) -> FinancialPlan {
    let mut plan = create_empty_plan(2026);
    let a = &mut plan.assumptions;
    a.phase = Phase::Retired;
    a.retirement_year = 2026.0;
    a.birth_year = Some(1961.0);
    a.monthly_withdrawal = Some(withdrawal);
    a.ahv_monthly = Some(2_000.0);
    a.pension_fund_monthly = Some(1_500.0);
    a.inflation = 0.015;
    plan.assets = vec![asset("etf", "ETF", AssetCategory::Free, 400_000.0, 0.0, 0.06)];
    plan
}

/// Someone who only saves into a fund, without crypto.
fn working(retirement_year: f64) -> FinancialPlan {
    let mut plan = test_plan();
    plan.assumptions.birth_year = Some(retirement_year - 65.0);
    plan.assumptions.retirement_year = retirement_year;
    plan.history.clear();
    plan.assets = vec![asset("etf", "ETF", AssetCategory::Free, 200_000.0, 800.0, 0.06)];
    plan
}

fn chance(plan: &FinancialPlan, share: f64, years: i32) -> Likelihood {
    validate_plan(plan).expect("valid");
    chance_of_shift(plan, Shift { share, years }, JANUARY).expect("a likelihood")
}

fn surplus(outcome: Outcome) -> f64 {
    match outcome {
        Outcome::Working { surplus_monthly, .. } => surplus_monthly,
        Outcome::Retired { .. } => unreachable!(),
    }
}

#[test]
fn moving_nothing_changes_nothing() {
    for plan in [retired(1_000.0), working(2036.0)] {
        assert_eq!(Some(chance(&plan, 0.0, 5)), likelihood(&plan, JANUARY));
    }
    let plan = working(2036.0);
    let outcome = run_shift(&plan, Shift { share: 0.0, years: 5 }, JANUARY);
    let (usual, expected) = (surplus(outcome.usual), surplus(run_scenario(&plan, Scenario::Base, JANUARY)));
    assert!((usual - expected).abs() < 0.01, "{usual} {expected}");
}

#[test]
fn bonds_protect_the_first_years_of_retirement_and_cost_the_last_ones() {
    let until = |likely: &Likelihood, age: i32| likely.by_age.iter().find(|(a, _)| *a == age).unwrap().1;
    let (none, half) = (chance(&retired(1_000.0), 0.0, 0), chance(&retired(1_000.0), 0.5, 0));
    assert!(until(&half, 85) > until(&none, 85));
    assert!(half.lasts < none.lasts);
}

#[test]
fn before_retirement_more_in_bonds_costs_return_and_softens_a_crash() {
    let plan = working(2046.0);
    let all = BOND_SHARES.map(|share| run_shift(&plan, Shift { share, years: 10 }, JANUARY));
    assert!(all.windows(2).all(|w| surplus(w[1].usual) < surplus(w[0].usual)));
    assert!(all.windows(2).all(|w| surplus(w[1].crash) > surplus(w[0].crash)));
    let sooner = run_shift(&plan, Shift { share: 0.5, years: 5 }, JANUARY);
    assert!(surplus(sooner.usual) > surplus(all[2].usual));
}

#[test]
fn the_periods_fit_into_the_years_left() {
    assert_eq!(shift_periods(&working(2056.0)), [5, 10]);
    assert_eq!(shift_periods(&working(2034.0)), [5, 7]);
    assert_eq!(shift_periods(&working(2029.0)), [2]);
    assert!(shift_periods(&working(2027.0)).is_empty());
    assert!(shift_periods(&retired(1_000.0)).is_empty());
    let mut account = working(2056.0);
    account.assets[0].risk = Some(Risk::Account);
    assert!(shift_periods(&account).is_empty() && !can_shift(&account));
}
