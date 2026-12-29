mod common;

use common::{asset, test_plan};
use finanzapp_core::*;

const JANUARY: CalendarDate = CalendarDate { year: 2026, month: 1, day: 1 };

/// The test plan, retiring at 65, without its history.
fn working(assets: Vec<Asset>) -> FinancialPlan {
    let mut plan = test_plan();
    plan.assumptions.birth_year = Some(1991.0);
    plan.history.clear();
    plan.assets = assets;
    plan
}

fn etf(balance: f64, monthly: f64) -> Asset {
    asset("etf", "ETF", AssetCategory::Free, balance, monthly, 0.06)
}

fn account(balance: f64, monthly: f64) -> Asset {
    asset("konto", "Sparkonto", AssetCategory::Free, balance, monthly, 0.005)
}

fn chance(plan: &FinancialPlan) -> f64 {
    validate_plan(plan).expect("valid");
    likelihood(plan, JANUARY).expect("a likelihood").lasts
}

fn found(plan: &FinancialPlan) -> Levers {
    validate_plan(plan).expect("valid");
    levers(plan, JANUARY).expect("levers")
}

fn share(levers: &Levers, is: impl Fn(Lever) -> bool) -> Option<f64> {
    levers.helpful.iter().find(|l| is(l.lever)).map(|l| l.lasts)
}

#[test]
fn saving_the_amount_shown_makes_the_plan_safe_and_less_does_not() {
    let plan = working(vec![etf(60_000.0, 500.0)]);
    let levers = found(&plan);
    assert_eq!(levers.today, chance(&plan));
    let Lever::SaveMore { monthly } = levers.helpful[0].lever else { panic!("{levers:?}") };

    // Really entered into the plan it is as shown, up to a few runs: the middle is kept at the
    // base case for each asset, and there it is one asset instead of two.
    let with = |more: f64| chance(&working(vec![etf(60_000.0, 500.0 + more)]));
    assert!((with(monthly) - levers.helpful[0].lasts).abs() < 0.003);
    assert!(with(monthly) >= 0.848 && with(monthly - 50.0) < 0.85, "{monthly}");
}

#[test]
fn never_more_to_save_than_the_salary_allows() {
    let levers = found(&working(vec![etf(1_000.0, 0.0)]));
    // 30 % of 6500 a month.
    assert_eq!(levers.helpful[0].lever, Lever::SaveMore { monthly: 1_950.0 });
    assert!(levers.helpful[0].lasts < 0.85);
}

#[test]
fn money_in_an_account_for_decades_helps_more_in_a_fund() {
    let levers = found(&working(vec![account(100_000.0, 800.0)]));
    let all = share(&levers, |l| l == Lever::AccountsToFund).unwrap();
    let contributions = share(&levers, |l| l == Lever::ContributionsToFund).unwrap();
    assert!(all > contributions && contributions > levers.today, "{levers:?}");
    assert_eq!(share(&levers, |l| matches!(l, Lever::HalfToBonds { .. })), None);

    // As if it were entered that way; without a fund in the plan it is a world ETF.
    let fund = asset("etf", "ETF", AssetCategory::Free, 100_000.0, 800.0, 0.07);
    assert_eq!(all, chance(&working(vec![fund])));
}

#[test]
fn crypto_goes_into_a_fund_only_if_less_is_expected_of_it() {
    let with = |expected| {
        let mut crypto = asset("btc", "Bitcoin", AssetCategory::Free, 80_000.0, 800.0, expected);
        crypto.risk = Some(Risk::Crypto);
        let levers = found(&working(vec![crypto, etf(1_000.0, 0.0)]));
        share(&levers, |l| l == Lever::SpeculationToFund).map(|lasts| lasts - levers.today)
    };
    assert!(with(0.0).unwrap() > 0.1, "{:?}", with(0.0));
    // Whoever trusts a high forecast is not told that the fund is safer.
    assert_eq!(with(0.15), None);
}

#[test]
fn bonds_in_the_last_years_before_retirement_can_help() {
    let mut plan = working(vec![etf(420_000.0, 0.0)]);
    plan.assumptions.birth_year = Some(1967.0);
    plan.assumptions.retirement_year = 2032.0;
    plan.assumptions.plan_until_age = Some(80.0);
    plan.assets[0].expected_return = 0.02;
    plan.assets[0].risk = Some(Risk::Stocks);
    let helps = (0..12).any(|i| {
        plan.assets[0].balance = 300_000.0 + 25_000.0 * f64::from(i);
        share(&found(&plan), |l| matches!(l, Lever::HalfToBonds { .. })).is_some()
    });
    assert!(helps);
}

#[test]
fn the_emergency_fund_stays_and_the_pillar_3a_stays_pillar_3a() {
    let cash = asset("notgroschen", "Notgroschen", AssetCategory::Cash, 90_000.0, 100.0, 0.005);
    let only_cash_is_calm = found(&working(vec![etf(50_000.0, 300.0), cash.clone()]));
    let to_fund = |l| matches!(l, Lever::AccountsToFund | Lever::ContributionsToFund);
    assert_eq!(share(&only_cash_is_calm, to_fund), None);

    let pillar3a = |expected| asset("3a", "Säule 3a", AssetCategory::Pillar3a, 60_000.0, 580.0, expected);
    let levers = found(&working(vec![pillar3a(0.005), cash.clone()]));
    // Taxed like a pillar 3a.
    let moved = share(&levers, |l| l == Lever::AccountsToFund).unwrap();
    assert_eq!(moved, chance(&working(vec![pillar3a(0.07), cash])));
}

#[test]
fn working_longer_helps_also_without_a_year_of_birth() {
    let plan = working(vec![etf(60_000.0, 500.0)]);
    let mut later = plan.clone();
    later.assumptions.retirement_year += 2.0;
    let longer = Lever::WorkLonger { years: 2, until_age: 67 };
    let lasts = share(&found(&plan), |l| l == longer).unwrap();
    assert_eq!(lasts, chance(&later));

    let mut unknown = plan;
    unknown.assumptions.birth_year = None;
    assert_eq!(share(&found(&unknown), |l| l == longer), Some(lasts));
}

#[test]
fn living_on_less_is_the_careful_amount() {
    let plan = working(vec![etf(60_000.0, 500.0)]);
    let likely = likelihood(&plan, JANUARY).unwrap();
    let last = *found(&plan).helpful.last().unwrap();
    assert_eq!(last.lever, Lever::LiveOnLess { monthly: likely.careful_monthly, instead_of: likely.need_monthly });
    assert!(last.lasts >= 0.85);
}

#[test]
fn everything_shown_helps() {
    for plan in [working(test_plan().assets), working(vec![account(50_000.0, 500.0), etf(50_000.0, 300.0)])] {
        let levers = found(&plan);
        assert!(!levers.helpful.is_empty());
        assert!(levers.helpful.iter().all(|l| l.lasts >= levers.today + 0.02 || l.lasts >= 0.85), "{levers:?}");
    }
}

#[test]
fn nothing_to_change_in_a_safe_plan_and_nothing_to_say_in_retirement() {
    let mut plan = working(vec![etf(3_000_000.0, 0.0)]);
    assert_eq!(found(&plan).helpful, []);
    plan.assumptions.phase = Phase::Retired;
    plan.assumptions.monthly_withdrawal = Some(1_000.0);
    assert_eq!(levers(&plan, JANUARY), None);
}

#[test]
fn a_fund_never_brings_more_than_a_world_etf() {
    let with = |expected| {
        let fund = asset("etf", "ETF", AssetCategory::Free, 1_000.0, 0.0, expected);
        broad_fund_return(&working(vec![fund, account(90_000.0, 0.0)]))
    };
    assert_eq!((with(0.05), with(0.12)), (0.05, 0.07));
}
