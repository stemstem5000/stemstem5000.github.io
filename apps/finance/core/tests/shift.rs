//! Stock funds and bonds: how likely the money lasts when a part is moved.

mod common;

use common::{asset, test_plan};
use finanzapp_core::*;

const JANUARY: CalendarDate = CalendarDate { year: 2026, month: 1, day: 1 };

fn retired(withdrawal: f64, crypto: f64) -> FinancialPlan {
    let mut plan = create_empty_plan(2026);
    let a = &mut plan.assumptions;
    a.phase = Phase::Retired;
    a.retirement_year = 2026.0;
    a.birth_year = Some(1961.0);
    a.monthly_withdrawal = Some(withdrawal);
    a.ahv_monthly = Some(2_000.0);
    a.pension_fund_monthly = Some(1_500.0);
    a.inflation = 0.015;
    plan.assets = vec![asset("etf", "ETF", AssetCategory::Free, 400_000.0 - crypto, 0.0, 0.06)];
    if crypto > 0.0 {
        plan.assets.push(asset("btc", "Bitcoin", AssetCategory::Free, crypto, 0.0, 0.1));
    }
    plan
}

fn working() -> FinancialPlan {
    let mut plan = test_plan();
    plan.assumptions.birth_year = Some(1971.0);
    plan.assumptions.retirement_year = 2036.0;
    plan.history.clear();
    plan.assets[1].balance = 200_000.0;
    plan.assets[2].balance = 100_000.0;
    plan
}

fn chance(plan: &FinancialPlan, what: Move, years: i32) -> Likelihood {
    validate_plan(plan).expect("valid");
    chance_of_shift(plan, Shift { what, years }, JANUARY).expect("a likelihood")
}

fn until(likely: &Likelihood, age: i32) -> f64 {
    likely.by_age.iter().find(|(a, _)| *a == age).unwrap().1
}

#[test]
fn moving_nothing_changes_nothing() {
    for plan in [retired(1_000.0, 80_000.0), working()] {
        assert_eq!(Some(chance(&plan, Move::ToBonds(0.0), 5)), likelihood(&plan, JANUARY));
    }
}

#[test]
fn bonds_protect_the_first_years_of_retirement_and_cost_the_last_ones() {
    let plan = retired(1_000.0, 0.0);
    let (none, half) = (chance(&plan, Move::ToBonds(0.0), 0), chance(&plan, Move::ToBonds(0.5), 0));
    assert!(until(&half, 85) > until(&none, 85));
    assert!(half.lasts < none.lasts);
}

#[test]
fn crypto_in_a_fund_is_as_if_it_had_been_there_from_the_start() {
    let moved = chance(&retired(1_000.0, 80_000.0), Move::CryptoToFund, 0);
    let fund = likelihood(&retired(1_000.0, 0.0), JANUARY).unwrap();
    assert!((moved.lasts - fund.lasts).abs() < 0.002, "{} {}", moved.lasts, fund.lasts);
}

#[test]
fn moving_much_crypto_before_retirement_helps_and_earlier_helps_more() {
    let plan = working();
    let [none, five, ten] = [(Move::ToBonds(0.0), 5), (Move::CryptoToFund, 5), (Move::CryptoToFund, 9)]
        .map(|(m, y)| chance(&plan, m, y).lasts);
    assert!(none < five && five < ten, "{none} {five} {ten}");
}

#[test]
fn a_crash_at_the_end_hits_crypto_less_in_a_fund() {
    let plan = working();
    let surplus = |what| match run_shift(&plan, Shift { what, years: 5 }, JANUARY).crash {
        Outcome::Working { surplus_monthly, .. } => surplus_monthly,
        Outcome::Retired { .. } => unreachable!(),
    };
    assert!(surplus(Move::CryptoToFund) > surplus(Move::ToBonds(0.0)));
}

#[test]
fn crypto_is_only_offered_to_those_who_have_some() {
    assert!(Move::options(&working()).contains(&Move::CryptoToFund));
    assert_eq!(Move::options(&retired(1_000.0, 0.0)).len(), 4);
    let mut plan = retired(1_000.0, 0.0);
    assert!(can_shift(&plan));
    plan.assets[0].risk = Some(Risk::Account);
    assert!(!can_shift(&plan));
}
