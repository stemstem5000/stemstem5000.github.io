mod common;

use common::{asset, test_plan};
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

fn exits(plan: &FinancialPlan) -> Vec<(CryptoExit, Likelihood)> {
    validate_plan(plan).expect("valid");
    crypto_exits(plan, JANUARY)
}

fn names(plan: &FinancialPlan) -> Vec<CryptoExit> {
    exits(plan).into_iter().map(|(exit, _)| exit).collect()
}

#[test]
fn only_the_ways_that_apply() {
    use CryptoExit::*;
    assert_eq!(names(&plan(2056.0, vec![etf(1_000.0, 500.0)])), []);
    let both = || vec![bitcoin(50_000.0, 300.0), etf(50_000.0, 300.0)];
    assert_eq!(names(&plan(2056.0, both())), [Never, LastYears(5), LastYears(10), NewMoney, Now]);
    assert_eq!(names(&plan(2034.0, both())), [Never, LastYears(5), NewMoney, Now]);
    assert_eq!(names(&plan(2028.0, both())), [Never, NewMoney, Now]);
    assert_eq!(names(&plan(2028.0, vec![bitcoin(50_000.0, 0.0)])), [Never, Now]);
    assert_eq!(names(&plan(2028.0, vec![bitcoin(0.0, 300.0), etf(50_000.0, 0.0)])), [Never, Now]);

    let mut retired = plan(2026.0, vec![bitcoin(50_000.0, 0.0), etf(300_000.0, 0.0)]);
    retired.assumptions.phase = Phase::Retired;
    retired.assumptions.monthly_withdrawal = Some(1_000.0);
    retired.assumptions.ahv_monthly = Some(2_000.0);
    retired.assumptions.pension_fund_monthly = Some(1_500.0);
    assert_eq!(names(&retired), [Never, Now]);
}

#[test]
fn never_is_the_plan_and_new_money_is_as_if_it_were_entered() {
    let entered = plan(2046.0, vec![bitcoin(50_000.0, 300.0), etf(50_000.0, 300.0)]);
    let exits = exits(&entered);
    assert_eq!(Some(&exits[0].1), likelihood(&entered, JANUARY).as_ref());

    let new_money = &exits.iter().find(|(exit, _)| *exit == CryptoExit::NewMoney).unwrap().1;
    let by_hand = likelihood(&plan(2046.0, vec![bitcoin(50_000.0, 0.0), etf(50_000.0, 600.0)]), JANUARY).unwrap();
    assert!((new_money.lasts - by_hand.lasts).abs() < 0.001);
}

#[test]
fn everything_now_is_as_if_there_were_no_crypto() {
    let now = exits(&plan(2046.0, vec![bitcoin(50_000.0, 300.0), etf(50_000.0, 300.0)])).pop().unwrap().1;
    let without = likelihood(&plan(2046.0, vec![etf(100_000.0, 600.0)]), JANUARY).unwrap();
    assert!((now.lasts - without.lasts).abs() < 0.001, "{} {}", now.lasts, without.lasts);
}

#[test]
fn with_much_crypto_earlier_is_safer_and_gives_up_the_rare_big_gain() {
    let exits = exits(&plan(2046.0, vec![bitcoin(100_000.0, 500.0), etf(50_000.0, 300.0)]));
    let of = |exit| &exits.iter().find(|(e, _)| *e == exit).unwrap().1;
    let lasts =
        [CryptoExit::Never, CryptoExit::LastYears(5), CryptoExit::LastYears(10), CryptoExit::Now].map(|e| of(e).lasts);
    assert!(lasts.is_sorted() && lasts[3] > lasts[0] + 0.1, "{lasts:?}");
    assert!(of(CryptoExit::NewMoney).lasts > lasts[0]);

    let range = |exit| of(exit).at_retirement.unwrap();
    let (never, now) = (range(CryptoExit::Never), range(CryptoExit::Now));
    assert!(now.low > never.low && now.middle > never.middle && now.high < never.high, "{never:?} {now:?}");
}
