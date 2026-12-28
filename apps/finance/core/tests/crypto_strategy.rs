mod common;

use common::{assert_close, asset, test_plan};
use finanzapp_core::CryptoStrategy::*;
use finanzapp_core::*;

const JANUARY: CalendarDate = CalendarDate { year: 2026, month: 1, day: 1 };

fn plan(retirement_year: f64, assets: Vec<Asset>) -> FinancialPlan {
    let mut plan = test_plan();
    plan.assumptions.birth_year = Some(retirement_year - 65.0);
    plan.assumptions.retirement_year = retirement_year;
    plan.history.clear();
    plan.assets = assets;
    plan
}

fn etf(balance: f64, monthly: f64) -> Asset {
    asset("etf", "ETF", AssetCategory::Free, balance, monthly, 0.06)
}

fn bitcoin(balance: f64, monthly: f64) -> Asset {
    asset("btc", "Bitcoin", AssetCategory::Free, balance, monthly, 0.1)
}

fn retired(crypto: f64) -> FinancialPlan {
    let mut plan = plan(2026.0, vec![bitcoin(crypto, 0.0), etf(400_000.0 - crypto, 0.0)]);
    let a = &mut plan.assumptions;
    a.phase = Phase::Retired;
    a.monthly_withdrawal = Some(1_000.0);
    a.ahv_monthly = Some(2_000.0);
    a.pension_fund_monthly = Some(1_500.0);
    plan
}

fn compare(plan: &FinancialPlan) -> CryptoComparison {
    validate_plan(plan).expect("valid");
    compare_crypto(plan, JANUARY).expect("crypto")
}

fn of(comparison: &CryptoComparison, strategy: CryptoStrategy) -> CryptoOutcome {
    *comparison.outcomes.iter().find(|o| o.strategy == strategy).unwrap()
}

#[test]
fn only_the_strategies_that_apply() {
    let names = |plan: &FinancialPlan| compare(plan).outcomes.iter().map(|o| o.strategy).collect::<Vec<_>>();
    let limits = [Keep, AtMost(0.3), AtMost(0.2), AtMost(0.1), AtMost(0.05)];
    assert_eq!(compare_crypto(&plan(2056.0, vec![etf(1_000.0, 500.0)]), JANUARY), None);
    let both = plan(2056.0, vec![bitcoin(50_000.0, 300.0), etf(50_000.0, 300.0)]);
    assert_eq!(names(&both), [&limits[..], &[NewMoneyToFund, AllToFund]].concat());
    let not_saving = plan(2056.0, vec![bitcoin(50_000.0, 0.0), etf(50_000.0, 300.0)]);
    assert_eq!(names(&not_saving), [&limits[..], &[AllToFund]].concat());
    assert_eq!(names(&retired(50_000.0)), [&limits[..], &[AllToFund]].concat());
}

#[test]
fn keeping_is_the_plan_and_all_in_the_fund_is_a_plan_without_crypto() {
    let entered = plan(2046.0, vec![bitcoin(50_000.0, 300.0), etf(50_000.0, 300.0)]);
    let comparison = compare(&entered);
    let keep = of(&comparison, Keep);
    let likely = likelihood(&entered, JANUARY).unwrap();
    assert_eq!((keep.lasts, keep.middle), (likely.lasts, likely.at_retirement.unwrap().middle));

    let without = likelihood(&plan(2046.0, vec![etf(100_000.0, 600.0)]), JANUARY).unwrap();
    let all = of(&comparison, AllToFund);
    assert!((all.lasts - without.lasts).abs() < 0.001);
    assert_close(all.middle, without.at_retirement.unwrap().middle, 0);
}

#[test]
fn the_average_of_a_single_year_is_the_one_of_the_formula() {
    let mut plan = plan(2028.0, vec![bitcoin(100_000.0, 0.0)]);
    plan.assumptions.inflation = 0.0;
    let comparison = compare(&plan);
    // One year of growth. Crypto is lowered so that it brings its return like a fund does.
    let bonus = (0.15_f64 * 0.15 / 2.0).exp();
    assert_close(of(&comparison, Keep).average.unwrap(), 110_000.0 * bonus, 3);
    assert_close(of(&comparison, AllToFund).average.unwrap(), 107_000.0 * bonus, 3);
}

#[test]
fn keeping_brings_more_on_average_and_the_fund_is_safer() {
    let comparison = compare(&plan(2046.0, vec![bitcoin(100_000.0, 500.0), etf(100_000.0, 500.0)]));
    let (keep, all) = (of(&comparison, Keep), of(&comparison, AllToFund));
    assert!(keep.average > all.average && keep.best > all.best, "{comparison:?}");
    assert!(keep.middle < all.middle && keep.lasts < all.lasts, "{comparison:?}");
    assert!(comparison.beats_fund < 0.5);
}

#[test]
fn a_lower_limit_takes_more_gains_and_is_between_keeping_and_moving_all() {
    for plan in [plan(2046.0, vec![bitcoin(100_000.0, 500.0), etf(100_000.0, 500.0)]), retired(200_000.0)] {
        let comparison = compare(&plan);
        let lasts =
            [Keep, AtMost(0.3), AtMost(0.2), AtMost(0.1), AtMost(0.05), AllToFund].map(|s| of(&comparison, s).lasts);
        assert!(lasts.windows(2).all(|w| w[1] >= w[0] - 0.01) && lasts[3] > lasts[0] + 0.05, "{lasts:?}");
        let averages =
            [Keep, AtMost(0.3), AtMost(0.2), AtMost(0.1), AtMost(0.05), AllToFund].map(|s| of(&comparison, s).average);
        assert!(averages.iter().rev().is_sorted(), "{averages:?}");
    }
}

#[test]
fn a_limit_that_is_never_reached_changes_nothing() {
    // It loses nearly everything, so it stays far below the limit.
    let mut coin = bitcoin(1_000.0, 0.0);
    coin.expected_return = -0.9;
    let comparison = compare(&plan(2046.0, vec![coin, etf(200_000.0, 500.0)]));
    let (keep, limited) = (of(&comparison, Keep), of(&comparison, AtMost(0.2)));
    assert_eq!((keep.lasts, keep.middle, keep.best), (limited.lasts, limited.middle, limited.best));
}

#[test]
fn at_the_break_even_crypto_wins_half_of_the_runs() {
    let with = |expected| {
        let mut coin = bitcoin(50_000.0, 300.0);
        coin.expected_return = expected;
        compare(&plan(2046.0, vec![coin, etf(50_000.0, 300.0)]))
    };
    let needed = with(0.1).break_even.unwrap();
    assert!((0.15..0.3).contains(&needed), "{needed}");
    assert!(with(needed).beats_fund >= 0.5 && with(needed - 0.01).beats_fund < 0.5);
}

#[test]
fn crypto_is_compared_until_retirement_like_the_amounts() {
    let mut only_crypto = plan(2036.0, vec![bitcoin(50_000.0, 0.0)]);
    only_crypto.assumptions.birth_year = Some(1971.0);
    let sooner = compare(&only_crypto).beats_fund;
    only_crypto.assumptions.birth_year = Some(1991.0);
    only_crypto.assumptions.retirement_year = 2056.0;
    // The longer it takes, the more the ups and downs cost.
    assert!(compare(&only_crypto).beats_fund < sooner - 0.05);
}
