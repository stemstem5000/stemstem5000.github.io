//! Costs per year are taken off the return, everywhere alike: a plan with them is the same as
//! one in which the return was entered after costs.

mod common;

use common::{assert_close, asset, test_plan};
use finanzapp_core::*;

const JANUARY: CalendarDate = CalendarDate { year: 2026, month: 1, day: 1 };

/// A fund, crypto and single stocks with costs, and the same with them taken off by hand.
fn plans(retired: bool) -> (FinancialPlan, FinancialPlan) {
    let mut with_costs = test_plan();
    with_costs.assumptions.birth_year = Some(1961.0);
    if retired {
        let a = &mut with_costs.assumptions;
        a.phase = Phase::Retired;
        a.retirement_year = 2026.0;
        a.monthly_withdrawal = Some(1_500.0);
        a.ahv_monthly = Some(2_000.0);
        a.pension_fund_monthly = Some(1_500.0);
    } else {
        with_costs.assumptions.birth_year = Some(1985.0);
        with_costs.assumptions.retirement_year = 2050.0;
    }
    with_costs.history.clear();
    with_costs.assets = vec![
        asset("etf", "ETF", AssetCategory::Free, 100_000.0, 500.0, 0.06),
        asset("btc", "Bitcoin", AssetCategory::Free, 20_000.0, 100.0, 0.1),
        asset("one", "Beispiel AG", AssetCategory::Free, 20_000.0, 0.0, 0.07),
        asset("3a", "Säule 3a", AssetCategory::Pillar3a, 50_000.0, 300.0, 0.05),
        asset("notgroschen", "Notgroschen", AssetCategory::Cash, 15_000.0, 0.0, 0.01),
    ];
    with_costs.assets[2].risk = Some(Risk::SingleStocks);
    let mut by_hand = with_costs.clone();
    for (i, costs) in [0.0025, 0.01, 0.002, 0.0075, 0.005].into_iter().enumerate() {
        with_costs.assets[i].costs = Some(costs);
        by_hand.assets[i].expected_return -= costs;
    }
    (validate_plan(&with_costs).expect("valid"), validate_plan(&by_hand).expect("valid"))
}

/// Two tests, so that they run at the same time.
#[test]
fn costs_count_the_same_in_every_calculation_while_working() {
    compare(false);
}

#[test]
fn costs_count_the_same_in_every_calculation_in_retirement() {
    compare(true);
}

fn compare(retired: bool) {
    let (a, b) = plans(retired);
    let (one, other) = (evaluate_plan(&a, JANUARY), evaluate_plan(&b, JANUARY));
    assert_eq!(one.summary, other.summary);
    assert_eq!(one.projection, other.projection);
    assert_eq!(one.drawdown, other.drawdown);
    assert_eq!(likelihood(&a, JANUARY), likelihood(&b, JANUARY));
    for scenario in Scenario::CASES.into_iter().chain(Scenario::stress_tests(&a)) {
        assert_eq!(run_scenario(&a, scenario, JANUARY), run_scenario(&b, scenario, JANUARY), "{scenario:?}");
        assert_eq!(scenario_course(&a, scenario, JANUARY), scenario_course(&b, scenario, JANUARY), "{scenario:?}");
    }
    for kind in COMPARED {
        assert_eq!(compare_with_fund(&a, kind, JANUARY), compare_with_fund(&b, kind, JANUARY));
    }
    let shift = Shift { share: 0.5, years: 5 };
    assert_eq!(chance_of_shift(&a, shift, JANUARY), chance_of_shift(&b, shift, JANUARY));
    if !retired {
        assert_eq!(run_shift(&a, shift, JANUARY), run_shift(&b, shift, JANUARY));
        assert_eq!(asset_spreads(&a, JANUARY), asset_spreads(&b, JANUARY));
        assert_eq!(levers(&a, JANUARY), levers(&b, JANUARY));
    }
}

#[test]
fn costs_lower_the_wealth_and_not_the_classification() {
    let mut plan = plans(false).0;
    plan.assets.truncate(1);
    plan.assets[0].expected_return = 0.045;
    plan.assets[0].costs = Some(0.01);
    assert_close(plan.assets[0].net_return(), 0.035, 12);
    // Estimated from the return itself: a fund is no calmer because it is expensive.
    assert_eq!(plan.assets[0].risk(), Risk::Stocks);
    let wealth = |plan: &FinancialPlan| evaluate_plan(plan, JANUARY).summary.wealth.at_retirement_real;
    let after = wealth(&plan);
    plan.assets[0].costs = None;
    assert!(wealth(&plan) > after * 1.1);
}
