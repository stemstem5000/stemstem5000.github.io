mod common;

use common::{assert_close, asset, test_plan};
use finanzapp_core::*;

const JANUARY: CalendarDate = CalendarDate { year: 2026, month: 1, day: 1 };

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
    assert_eq!(run_scenario(&plan, Scenario::Base, JANUARY), expected);

    let plan = retired(300_000.0, 0.03, 95.0);
    let d = evaluate_plan(&plan, JANUARY).drawdown.unwrap();
    assert_eq!(run_scenario(&plan, Scenario::Base, JANUARY), Outcome::from(&d));
}

#[test]
fn only_the_bull_case_is_better_than_the_base_case() {
    let mut pensioner = retired(300_000.0, 0.05, 95.0);
    pensioner.assumptions.pension_fund_monthly = Some(500.0);
    for scenario in [Scenario::Bear, Scenario::HigherInflation, Scenario::Crash] {
        assert!(surplus(&test_plan(), scenario) < surplus(&test_plan(), Scenario::Base), "{scenario:?}");
        assert!(max(&pensioner, scenario) < max(&pensioner, Scenario::Base), "{scenario:?}");
    }
    assert!(surplus(&test_plan(), Scenario::Bull) > surplus(&test_plan(), Scenario::Base));
    assert!(max(&pensioner, Scenario::Bull) > max(&pensioner, Scenario::Base));
}

#[test]
fn in_retirement_the_crash_hits_the_first_full_year() {
    // 2026: 12'000 spent, 60'000 left. 2027: 12'000 spent, then 48'000 lose 40 %: 28'800,
    // enough for 2028 and 2029 but not for 2030 (without return).
    let mut plan = retired(72_000.0, 0.0, 74.0);
    plan.assets[0].risk = Some(Risk::Stocks);
    assert!(run_scenario(&plan, Scenario::Base, JANUARY).is_enough());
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
fn the_cases_move_the_return_by_the_risk_of_the_asset() {
    let returns = |rate: f64, risk: Option<Risk>| {
        let mut a = asset("x", "X", AssetCategory::Free, 0.0, 0.0, rate);
        a.risk = risk;
        Scenario::CASES.map(|s| (s.expected_return(&a, 0.004) * 10_000.0).round() / 100.0)
    };
    assert_eq!(returns(0.05, None), [0.4, 3.0, 5.0, 7.0]);
    assert_eq!(returns(0.03, None), [0.4, 1.5, 3.0, 4.5]);
    assert_eq!(returns(0.01, None), [0.4, 0.5, 1.0, 1.5]);
    assert_eq!(returns(0.08, Some(Risk::Speculative)), [0.4, 3.0, 8.0, 13.0]);
    // Not below zero, but a loss that is planned stays.
    assert_eq!(returns(0.03, Some(Risk::Speculative)), [0.4, 0.0, 3.0, 8.0]);
    assert_eq!(returns(-0.01, Some(Risk::Stocks)), [0.4, -1.0, -1.0, 1.0]);
}

#[test]
fn the_bear_case_calculates_with_the_lower_return() {
    // 2027 and 2028 grow by 3 % instead of 5 %.
    let own = 300_000.0 * 1.03 * 1.03 * 0.04 / 12.0;
    assert_close(surplus(&worker(2029.0), Scenario::Bear), own - 1_000.0, 6);
}

#[test]
fn without_investing_everything_brings_what_the_emergency_fund_does() {
    // 400'000 grow by 1 % in 2027 and 2028, whatever they brought before; the fund itself pays no pension.
    let mut plan = worker(2029.0);
    plan.assets.push(asset("konto", "Sparkonto", AssetCategory::Free, 100_000.0, 0.0, 0.002));
    plan.assets.push(asset("notgroschen", "Notgroschen", AssetCategory::Cash, 20_000.0, 0.0, 0.01));
    let capital = 400_000.0 * 1.01 * 1.01;
    let own = surplus(&plan, Scenario::SavingOnly) + 1_000.0;
    // Less than 4 %, as from 65 to 95 it must last in the account: then it is just used up.
    assert!(own < capital * 0.04 / 12.0);
    assert_close(saving_withdrawal_rate(&plan).unwrap() * capital / 12.0, own, 6);
    let prices = 1.0 + plan.assumptions.inflation;
    let mut left = capital;
    for year in 0..31 {
        left = (left - own * 12.0 * prices.powi(year)) * 1.01;
    }
    assert_close(left, 0.0, 2);
    // A careful rate that lasts anyway stays.
    let mut careful = plan.clone();
    careful.assumptions.withdrawal_rate = 0.015;
    assert_eq!(saving_withdrawal_rate(&careful), None);
    assert!(surplus(&plan, Scenario::SavingOnly) < surplus(&plan, Scenario::Bear));

    // In retirement without return or inflation: 120'000 last exactly ten years of 12'000.
    let pensioner = retired(120_000.0, 0.05, 79.0);
    assert!(run_scenario(&pensioner, Scenario::SavingOnly, JANUARY).is_enough());
    assert_close(max(&pensioner, Scenario::SavingOnly), 1_000.0, 0);
}

#[test]
fn risk_is_estimated_until_it_is_chosen() {
    let mut a = asset("x", "X", AssetCategory::Free, 0.0, 0.0, 0.06);
    assert_eq!(a.risk(), Risk::Stocks);
    a.expected_return = 0.03;
    assert_eq!(a.risk(), Risk::Mixed);
    a.expected_return = 0.01;
    assert_eq!(a.risk(), Risk::Account);
    a.risk = Some(Risk::SingleStocks);
    assert_eq!(a.risk(), Risk::SingleStocks);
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

#[test]
fn the_base_course_is_the_plan_and_the_other_cases_lie_around_it() {
    let plan = test_plan();
    let Course::Working(base) = scenario_course(&plan, Scenario::Base, JANUARY) else { panic!("not retired") };
    assert_eq!(base, evaluate_plan(&plan, JANUARY).projection);
    let last = |scenario| match scenario_course(&plan, scenario, JANUARY) {
        Course::Working(p) => p.rows.last().unwrap().total,
        Course::Retired(d) => panic!("{d:?}"),
    };
    assert!(last(Scenario::Bear) < last(Scenario::Base));
    assert!(last(Scenario::Base) < last(Scenario::Bull));

    let pensioner = retired(300_000.0, 0.03, 95.0);
    let Course::Retired(base) = scenario_course(&pensioner, Scenario::Base, JANUARY) else { panic!("retired") };
    assert_eq!(Some(base), evaluate_plan(&pensioner, JANUARY).drawdown);
}

#[test]
fn crypto_is_recognised_by_the_name() {
    for name in ["Bitcoin", "BTC", "btc wallet", "ETH", "Ethereum-ETF", "Krypto", "Kryptowährungen", "Meine Bitcoins"]
    {
        assert!(is_crypto_name(name), "{name}");
    }
    for name in ["ETF", "Methode", "Aktien Schweiz", "Säule 3a", "Ada", "Sol", ""] {
        assert!(!is_crypto_name(name), "{name}");
    }
    // Even with a low return; a choice always wins.
    let mut a = asset("x", "BTC", AssetCategory::Free, 0.0, 0.0, 0.0);
    assert_eq!(a.risk(), Risk::Crypto);
    a.risk = Some(Risk::Stocks);
    assert_eq!(a.risk(), Risk::Stocks);
}

#[test]
fn the_former_choice_of_crypto_or_single_stocks_is_told_apart_by_the_name() {
    let mut a = asset("x", "Bitcoin", AssetCategory::Free, 0.0, 0.0, 0.1);
    a.risk = Some(Risk::Speculative);
    assert_eq!(a.risk(), Risk::Crypto);
    a.name = "Nestlé".to_owned();
    assert_eq!(a.risk(), Risk::SingleStocks);
}

#[test]
fn worthless_crypto_leaves_the_rest_as_expected() {
    // 2027 and 2028 grow by 5 %; the crypto is gone at the end.
    let mut plan = worker(2029.0);
    assert_eq!(Scenario::stress_tests(&plan), [Scenario::HigherInflation, Scenario::Crash]);
    plan.assets.push(asset("btc", "Bitcoin", AssetCategory::Free, 50_000.0, 0.0, 0.1));
    assert_eq!(Scenario::stress_tests(&plan), [Scenario::HigherInflation, Scenario::Crash, Scenario::CryptoWorthless]);
    let own = 300_000.0 * 1.05 * 1.05 * 0.04 / 12.0;
    assert_close(surplus(&plan, Scenario::CryptoWorthless), own - 1_000.0, 6);

    // In retirement it is gone after the first full year; the rest is enough for exactly as long.
    let mut pensioner = retired(120_000.0, 0.0, 79.0);
    pensioner.assets.push(asset("btc", "Bitcoin", AssetCategory::Free, 60_000.0, 0.0, 0.0));
    assert!(max(&pensioner, Scenario::CryptoWorthless) < max(&pensioner, Scenario::Base));
    assert!(max(&pensioner, Scenario::CryptoWorthless) > 1_000.0);
}

fn shock(plan: &FinancialPlan, scenario: Scenario, year: i32) -> f64 {
    match run_shock(plan, Shock { scenario, case: Scenario::Base, year }, JANUARY) {
        Outcome::Working { surplus_monthly, .. } => surplus_monthly,
        other => panic!("{other:?}"),
    }
}

#[test]
fn an_early_crash_only_hits_what_is_saved_so_far() {
    // Without savings the moment does not matter, for something that does not recover.
    let mut plan = worker(2040.0);
    plan.assets[0].risk = Some(Risk::SingleStocks);
    assert_close(shock(&plan, Scenario::Crash, 2027), shock(&plan, Scenario::Crash, 2039), 6);
    plan.assets[0].monthly_contribution = 500.0;
    assert!(shock(&plan, Scenario::Crash, 2027) > shock(&plan, Scenario::Crash, 2033));
    assert!(shock(&plan, Scenario::Crash, 2033) > shock(&plan, Scenario::Crash, 2039));
    // The stress test is the last of these moments, too late to recover.
    assert_eq!(shock(&plan, Scenario::Crash, 2039), surplus(&plan, Scenario::Crash));
}

#[test]
fn a_recovery_brings_broad_investments_back_to_where_they_were() {
    // Crash in 2027, back at 300'000 by the end of 2033, then six years of 5 %.
    let mut plan = worker(2040.0);
    let own = 300_000.0 * 1.05f64.powi(6) * 0.04 / 12.0;
    assert_close(shock(&plan, Scenario::Crash, 2027), own - 1_000.0, 6);
    assert!(shock(&plan, Scenario::Crash, 2027) < surplus(&plan, Scenario::Base));
    // Nobody can count on it for single stocks.
    plan.assets[0].risk = Some(Risk::SingleStocks);
    let own = 300_000.0 * 0.3 * 1.05f64.powi(12) * 0.04 / 12.0;
    assert_close(shock(&plan, Scenario::Crash, 2027), own - 1_000.0, 6);
}

#[test]
fn after_the_end_of_crypto_its_savings_go_into_a_world_etf() {
    let mut plan = worker(2040.0);
    plan.assets = vec![asset("btc", "Bitcoin", AssetCategory::Free, 50_000.0, 100.0, 0.1)];
    // The savings of 2030 to 2039 at 7 %, not at the 10 % expected of crypto.
    let own = (0..10).map(|years| 1_200.0 * 1.07f64.powi(years)).sum::<f64>() * 0.04 / 12.0;
    assert_close(shock(&plan, Scenario::CryptoWorthless, 2030), own - 1_000.0, 6);
    assert_eq!(shock(&plan, Scenario::CryptoWorthless, 2039), surplus(&plan, Scenario::CryptoWorthless));
}

#[test]
fn the_moments_to_compare_lie_between_today_and_retirement() {
    assert_eq!(shock_years(&worker(2056.0)), [2027, 2041, 2050, 2055]);
    assert_eq!(shock_years(&worker(2030.0)), [2027, 2028, 2029]);
    assert_eq!(shock_years(&worker(2028.0)), [2027]);
    assert!(shock_years(&worker(2027.0)).is_empty());
}

#[test]
fn an_event_can_happen_in_the_bear_and_the_bull_case_too() {
    // 2027 grows by 3, 5 or 7 %, 2028 loses 40 %.
    let plan = worker(2029.0);
    for (case, rate) in Scenario::EVENT_CASES.into_iter().zip([1.03, 1.05, 1.07]) {
        let own = 300_000.0 * rate * 0.6 * 0.04 / 12.0;
        let Outcome::Working { surplus_monthly, .. } =
            run_shock(&plan, Shock { scenario: Scenario::Crash, case, year: 2028 }, JANUARY)
        else {
            panic!("not retired")
        };
        assert_close(surplus_monthly, own - 1_000.0, 6);
        assert_eq!(
            run_event(&plan, case, Scenario::Crash, JANUARY),
            run_shock(&plan, Shock { scenario: Scenario::Crash, case, year: 2028 }, JANUARY)
        );
    }
    // In the base case it is the stress test; in retirement each case ends better than the one before.
    assert_eq!(
        run_event(&plan, Scenario::Base, Scenario::Crash, JANUARY),
        run_scenario(&plan, Scenario::Crash, JANUARY)
    );
    let pensioner = retired(300_000.0, 0.05, 95.0);
    let max = Scenario::EVENT_CASES.map(|case| match run_event(&pensioner, case, Scenario::Crash, JANUARY) {
        Outcome::Retired { max_monthly, .. } => max_monthly,
        other => panic!("{other:?}"),
    });
    assert!(max[0] < max[1] && max[1] < max[2], "{max:?}");
}

#[test]
fn the_world_etf_after_crypto_follows_the_case() {
    assert_eq!(Scenario::EVENT_CASES.map(|c| (c.world_etf_return() * 100.0).round()), [5.0, 7.0, 9.0]);
}

#[test]
fn the_figures_of_a_case_follow_its_returns() {
    let plan = test_plan();
    assert_eq!(case_summary(&plan, Scenario::Base, JANUARY), evaluate_plan(&plan, JANUARY).summary);
    // 2027 and 2028 grow by 3 % instead of 5 %, and so does the price; today stays the same.
    let mut plan = worker(2029.0);
    plan.assets[0].unit_price = Some(100.0);
    let bear = case_summary(&plan, Scenario::Bear, JANUARY).assets.remove(0);
    assert_close(bear.current_balance, 300_000.0, 6);
    assert_close(bear.value_at_retirement, 300_000.0 * 1.03 * 1.03, 6);
    assert_close(bear.unit_price_at_retirement.unwrap(), 100.0 * 1.03f64.powi(3), 6);
}

#[test]
fn without_investing_there_is_one_account_and_one_for_the_pillar_3a() {
    let mut plan = worker(2029.0);
    plan.assets[0].monthly_contribution = 100.0;
    plan.assets[0].contribution_day = Some(1.0);
    plan.assets[0].unit_price = Some(100.0);
    plan.assets.push(asset("3a", "Säule 3a", AssetCategory::Pillar3a, 50_000.0, 0.0, 0.04));
    plan.assets.push(asset("3a-2", "finpension Global 100", AssetCategory::Pillar3a, 5_000.0, 100.0, 0.06));
    plan.assets.push(asset("btc", "Bitcoin", AssetCategory::Free, 10_000.0, 50.0, 0.1));
    plan.assets.push(asset("notgroschen", "Notgroschen", AssetCategory::Cash, 20_000.0, 0.0, 0.01));
    plan.history = vec![common::snapshot(2025, &[("etf", 200_000.0), ("btc", 5_000.0)], &[])];

    let assets = case_assets(&plan, Scenario::SavingOnly);
    let shown: Vec<_> = assets.iter().map(|a| (a.name.as_str(), a.balance, a.monthly_contribution)).collect();
    assert_eq!(shown, [("Konto", 310_000.0, 150.0), ("3a-Konto", 55_000.0, 100.0), ("Notgroschen", 20_000.0, 0.0)]);
    assert!(assets.iter().all(|a| a.expected_return == 0.01));
    assert_eq!(case_assets(&plan, Scenario::Base).len(), 5);

    let summary = case_summary(&plan, Scenario::SavingOnly, JANUARY);
    assert_close(summary.assets[1].current_balance, 55_000.0, 6);
    assert_eq!(
        summary.assets.iter().map(|a| a.name.as_str()).collect::<Vec<_>>(),
        ["Konto", "3a-Konto", "Notgroschen"]
    );
    assert_close(summary.assets[0].current_balance, 310_000.0, 6);
    assert_close(summary.assets[0].annual_contribution, 1_800.0, 6);
    assert_eq!(summary.assets[0].unit_price_at_retirement, None);
    assert_close(summary.assets.iter().map(|a| a.share_at_retirement).sum(), 1.0, 6);
    assert_close(summary.assets.iter().map(|a| a.value_at_retirement).sum(), summary.wealth.at_retirement_nominal, 6);

    // The years show the same assets, the past ones too, and nothing is lost on the way.
    let Course::Working(projection) = scenario_course(&plan, Scenario::SavingOnly, JANUARY) else {
        panic!("not retired")
    };
    assert_close(projection.rows[0].balances["etf"], 205_000.0, 6);
    for row in &projection.rows {
        assert!(!row.balances.contains_key("btc") && !row.balances.contains_key("3a-2"));
        assert_close(row.balances.values().sum(), row.total, 6);
    }

    // In retirement as well.
    let mut pensioner = retired(120_000.0, 0.05, 79.0);
    pensioner.assets.push(asset("btc", "Bitcoin", AssetCategory::Free, 10_000.0, 0.0, 0.1));
    let Course::Retired(d) = scenario_course(&pensioner, Scenario::SavingOnly, JANUARY) else { panic!("retired") };
    assert!(d.rows.iter().all(|r| r.balances.len() == 1 && (r.balances["etf"] - r.total).abs() < 1e-6));
}
