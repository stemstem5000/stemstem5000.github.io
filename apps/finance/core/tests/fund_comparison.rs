mod common;

use common::{assert_close, asset, test_plan};
use finanzapp_core::FundStrategy::*;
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

fn compare(plan: &FinancialPlan) -> FundComparison {
    validate_plan(plan).expect("valid");
    compare_with_fund(plan, Risk::Crypto, JANUARY).expect("crypto")
}

fn of(comparison: &FundComparison, strategy: FundStrategy) -> FundOutcome {
    *comparison.outcomes.iter().find(|o| o.strategy == strategy).unwrap()
}

#[test]
fn only_the_strategies_that_apply() {
    let names = |plan: &FinancialPlan| compare(plan).outcomes.iter().map(|o| o.strategy).collect::<Vec<_>>();
    let limits = [Keep, AtMost(0.3), AtMost(0.2), AtMost(0.1), AtMost(0.05)];
    assert_eq!(compare_with_fund(&plan(2056.0, vec![etf(1_000.0, 500.0)]), Risk::Crypto, JANUARY), None);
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
fn keeping_brings_more_in_the_middle_and_the_fund_is_better_in_a_bad_course() {
    let comparison = compare(&plan(2046.0, vec![bitcoin(100_000.0, 500.0), etf(100_000.0, 500.0)]));
    let (keep, all) = (of(&comparison, Keep), of(&comparison, AllToFund));
    assert!(keep.middle > all.middle && keep.high > all.high, "{comparison:?}");
    assert!(keep.low < all.low, "{comparison:?}");
    assert!(comparison.beats_fund > 0.5);
}

#[test]
fn a_lower_limit_gives_up_the_best_courses() {
    for plan in [plan(2046.0, vec![bitcoin(100_000.0, 500.0), etf(100_000.0, 500.0)]), retired(200_000.0)] {
        let comparison = compare(&plan);
        let high =
            [Keep, AtMost(0.3), AtMost(0.2), AtMost(0.1), AtMost(0.05), AllToFund].map(|s| of(&comparison, s).high);
        assert!(high.iter().rev().is_sorted(), "{high:?}");
    }
}

#[test]
fn a_limit_that_is_never_reached_changes_nothing() {
    // It loses nearly everything, so it stays far below the limit.
    let mut coin = bitcoin(1_000.0, 0.0);
    coin.expected_return = -0.9;
    let comparison = compare(&plan(2046.0, vec![coin, etf(200_000.0, 500.0)]));
    let (keep, limited) = (of(&comparison, Keep), of(&comparison, AtMost(0.2)));
    assert_eq!((keep.lasts, keep.middle, keep.high), (limited.lasts, limited.middle, limited.high));
}

#[test]
fn the_same_return_wins_about_half_of_the_runs() {
    let mut coin = bitcoin(50_000.0, 0.0);
    coin.expected_return = 0.06;
    let beats = compare(&plan(2046.0, vec![coin, etf(50_000.0, 300.0)])).beats_fund;
    assert!((beats - 0.5).abs() < 0.03, "{beats}");
}

#[test]
fn single_stocks_are_compared_on_their_own() {
    let mut stock = asset("stock", "Meine Firma", AssetCategory::Free, 100_000.0, 200.0, 0.09);
    stock.risk = Some(Risk::SingleStocks);
    let plan = plan(2046.0, vec![stock, bitcoin(20_000.0, 0.0), etf(100_000.0, 500.0)]);
    validate_plan(&plan).expect("valid");
    let of_kind = |kind| compare_with_fund(&plan, kind, JANUARY).expect("comparable");
    let (stocks, crypto) = (of_kind(Risk::SingleStocks), of_kind(Risk::Crypto));
    assert_eq!((stocks.kind, crypto.kind), (Risk::SingleStocks, Risk::Crypto));
    // Keeping is the same plan, whatever it is compared with.
    assert_eq!(of(&stocks, Keep), of(&crypto, Keep));
    assert!(of(&stocks, AllToFund).low > of(&stocks, Keep).low);
}
