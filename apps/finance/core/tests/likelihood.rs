mod common;

use common::{assert_close, asset, test_plan};
use finanzapp_core::*;

const JANUARY: CalendarDate = CalendarDate { year: 2026, month: 1, day: 1 };

/// Age 70 in 2026 with pensions of 3000 a month; takes `withdrawal` from the wealth.
fn retired(balance: f64, risk: Risk, withdrawal: f64) -> FinancialPlan {
    let mut plan = create_empty_plan(2026);
    let a = &mut plan.assumptions;
    a.phase = Phase::Retired;
    a.retirement_year = 2021.0;
    a.birth_year = Some(1956.0);
    a.monthly_withdrawal = Some(withdrawal);
    a.ahv_monthly = Some(1_200.0);
    a.pension_fund_monthly = Some(1_700.0);
    a.plan_until_age = Some(95.0);
    a.inflation = 0.015;
    plan.assets = vec![asset("etf", "ETF", AssetCategory::Free, balance, 0.0, 0.04)];
    plan.assets[0].risk = Some(risk);
    plan
}

/// The test plan with a year of birth, so that it retires at 65.
fn working() -> FinancialPlan {
    let mut plan = test_plan();
    plan.assumptions.birth_year = Some(1991.0);
    plan
}

fn without_ups_and_downs(mut plan: FinancialPlan) -> FinancialPlan {
    plan.assets.iter_mut().for_each(|a| a.risk = Some(Risk::Account));
    plan
}

fn chance(plan: &FinancialPlan) -> Likelihood {
    validate_plan(plan).expect("valid");
    likelihood(plan, JANUARY).expect("comparable")
}

#[test]
fn without_ups_and_downs_it_is_the_drawdown_with_a_steady_return() {
    for stays_same in [false, true] {
        let mut plan = retired(300_000.0, Risk::Account, 1_000.0);
        plan.assumptions.withdrawal_stays_same = stays_same;
        plan.assets.push(asset("3a", "3a", AssetCategory::Pillar3a, 80_000.0, 0.0, 0.03));
        plan.assets.push(asset("cash", "Notgroschen", AssetCategory::Cash, 20_000.0, 0.0, 0.0));
        let plan = without_ups_and_downs(plan);
        let max = evaluate_plan(&plan, JANUARY).drawdown.unwrap();
        let careful = chance(&plan).careful_monthly;
        assert!((0.0..=10.0).contains(&(max.max_monthly - careful)), "{} {careful}", max.max_monthly);

        for (withdrawal, lasts) in [(max.max_withdrawal() - 5.0, 1.0), (max.max_withdrawal() + 5.0, 0.0)] {
            let mut plan = plan.clone();
            plan.assumptions.monthly_withdrawal = Some(withdrawal);
            assert_eq!(chance(&plan).lasts, lasts);
        }
    }
}

#[test]
fn it_runs_out_in_the_same_year_as_the_drawdown() {
    let plan = retired(150_000.0, Risk::Account, 1_000.0);
    let runs_out = evaluate_plan(&plan, JANUARY).drawdown.unwrap().runs_out_age.unwrap();
    let by_age = chance(&plan).by_age;
    assert_eq!(by_age.iter().find(|(_, share)| *share == 0.0).unwrap().0, runs_out);
    assert_eq!((by_age[0], by_age.last().unwrap().0), ((70, 1.0), 95));
}

#[test]
fn without_ups_and_downs_the_wealth_at_retirement_is_the_one_of_the_plan() {
    for grows in [false, true] {
        let mut plan = without_ups_and_downs(working());
        plan.assumptions.emergency_fund_grows_with_inflation = grows;
        plan.assumptions.contributions_grow_with_inflation = grows;
        let expected = evaluate_plan(&plan, JANUARY).summary.wealth.at_retirement_real;
        let range = chance(&plan).at_retirement.unwrap();
        assert_close(range.low, expected, 2);
        assert_close(range.middle, expected, 2);
        assert_close(range.high, expected, 2);
    }
}

#[test]
fn the_plan_is_in_the_middle_of_what_may_come() {
    let plan = working();
    let expected = evaluate_plan(&plan, JANUARY).summary.wealth.at_retirement_real;
    let likely = chance(&plan);
    let Range { low, middle, high } = likely.at_retirement.unwrap();
    assert!(low < expected * 0.8 && high > expected * 1.4, "{low} {high}");
    assert!((middle / expected - 1.0).abs() < 0.15, "{middle} {expected}");
    assert_eq!((likely.retirement_age, likely.age_assumed), (Some(65), false));
}

#[test]
fn the_expected_return_is_the_middle_whatever_the_risk() {
    for risk in [Risk::Mixed, Risk::Stocks, Risk::SingleStocks, Risk::Crypto] {
        let mut plan = working();
        plan.assumptions.retirement_year = 2028.0;
        plan.assumptions.inflation = 0.0;
        plan.history.clear();
        plan.assets = vec![asset("x", "X", AssetCategory::Free, 100_000.0, 0.0, 0.1)];
        plan.assets[0].risk = Some(risk);
        // One year of growth.
        let middle = chance(&plan).at_retirement.unwrap().middle;
        assert!((middle / 110_000.0 - 1.0).abs() < 0.01, "{risk:?}: {middle}");
    }
}

#[test]
fn a_steady_return_looks_safer_than_it_is() {
    let mut plan = retired(400_000.0, Risk::Stocks, 0.0);
    plan.assumptions.monthly_withdrawal = Some(1.0);
    let steady = evaluate_plan(&plan, JANUARY).drawdown.unwrap().max_withdrawal();
    plan.assumptions.monthly_withdrawal = Some(steady);
    let likely = chance(&plan);
    assert!((0.35..0.6).contains(&likely.lasts), "{}", likely.lasts);
    assert_eq!(likely.safety(), Safety::Uncertain);

    // The careful amount lasts as often as it says.
    plan.assumptions.monthly_withdrawal = Some(likely.careful_monthly - likely.pensions_monthly);
    let careful = chance(&plan);
    assert!((0.85..0.87).contains(&careful.lasts), "{}", careful.lasts);
    assert_eq!(careful.safety(), Safety::Safe);
}

#[test]
fn more_wealth_and_a_lower_need_never_make_it_worse() {
    let shares = |plans: Vec<FinancialPlan>| plans.iter().map(|p| chance(p).lasts).collect::<Vec<_>>();
    let richer = shares((1..12).map(|i| retired(50_000.0 * f64::from(i), Risk::Mixed, 1_200.0)).collect());
    assert!(richer.is_sorted(), "{richer:?}");
    let dearer = shares((1..12).map(|i| retired(300_000.0, Risk::Stocks, 200.0 * f64::from(i))).collect());
    assert!(dearer.iter().rev().is_sorted(), "{dearer:?}");
    assert!(dearer[0] > 0.95 && dearer[10] < 0.2, "{dearer:?}");
}

#[test]
fn the_same_plan_gives_the_same_figures_and_the_share_only_falls_with_age() {
    let likely = chance(&working());
    assert_eq!(likely, chance(&working()));
    assert!(likely.by_age.iter().rev().is_sorted_by_key(|(_, share)| *share));
    assert_eq!(likely.by_age.last().unwrap().1, likely.lasts);
}

#[test]
fn without_a_year_of_birth_retirement_is_at_65() {
    let plan = test_plan();
    let assumed = chance(&plan);
    assert!(assumed.age_assumed);
    assert_eq!(assumed.lasts, chance(&working()).lasts);
}

#[test]
fn nothing_to_say_without_a_need_or_without_money() {
    let mut plan = working();
    plan.assumptions.target_replacement_rate = 0.0;
    assert_eq!(likelihood(&plan, JANUARY), None);
    let mut plan = working();
    plan.assets.retain(|a| a.category == AssetCategory::Cash);
    assert_eq!(likelihood(&plan, JANUARY), None);
}

#[test]
fn events_make_it_less_likely() {
    for plan in [working(), retired(400_000.0, Risk::Stocks, 1_300.0)] {
        let last = plan.assumptions.retirement_year() - 1;
        let of = |event| chance_of_event(&plan, Scenario::Base, event, last, JANUARY).unwrap().lasts;
        let usual = of(None);
        assert_eq!(usual, chance(&plan).lasts);
        for event in Scenario::stress_tests(&plan) {
            assert!(of(Some(event)) < usual, "{event:?}: {} {usual}", of(Some(event)));
        }
    }
}

#[test]
fn the_single_runs_add_up_to_the_likelihood() {
    let mut fixed = retired(300_000.0, Risk::Stocks, 1_500.0);
    fixed.assumptions.withdrawal_stays_same = true;
    for plan in [working(), retired(300_000.0, Risk::Stocks, 1_500.0), fixed] {
        let (likely, runs) = (chance(&plan), all_runs(&plan, JANUARY).unwrap());
        assert_eq!(runs.monthly.len(), RUNS);
        assert!(runs.monthly.is_sorted());
        assert_eq!(share_at_least(&runs.monthly, likely.need_monthly), likely.lasts);
        // The careful amount is the one that 85 % of the runs allow, rounded down to ten francs.
        let careful = runs.monthly[runs.monthly.len() * 15 / 100];
        assert!((-1.0..=11.0).contains(&(careful - likely.careful_monthly)), "{careful} {}", likely.careful_monthly);
        assert_eq!(runs.at_retirement.is_some(), likely.at_retirement.is_some());
        if let Some((wealth, range)) = runs.at_retirement.zip(likely.at_retirement) {
            assert_eq!(share_at_least(&wealth, range.low), 0.9);
        }
    }
}

#[test]
fn the_cases_without_ups_and_downs_end_like_the_overview() {
    let plan = working();
    let ends = steady_ends(&plan, JANUARY);
    assert_eq!(ends.iter().map(|end| end.case).collect::<Vec<_>>(), Scenario::CASES);
    for end in &ends {
        let summary = case_summary(&plan, end.case, JANUARY);
        assert_close(end.at_retirement.unwrap(), summary.wealth.at_retirement_real, 4);
        assert_eq!(end.monthly, summary.pension.total_monthly);
    }
    assert!(ends.is_sorted_by(|a, b| a.monthly < b.monthly));

    let plan = retired(300_000.0, Risk::Stocks, 1_500.0);
    let ends = steady_ends(&plan, JANUARY);
    // The base case is what every run of the plan would be without ups and downs.
    let runs = all_runs(&without_ups_and_downs(plan), JANUARY).unwrap();
    assert!((ends[2].monthly - runs.monthly[0]).abs() < 1.0);
    assert!(ends.len() == 4 && ends.iter().all(|end| end.at_retirement.is_none() && end.monthly > 2_900.0));
}
