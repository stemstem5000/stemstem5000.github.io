mod common;

use common::{assert_close, asset};
use finanzapp_core::capital_tax::{CANTONS, Canton, capital_tax};
use finanzapp_core::*;

const JANUARY: CalendarDate = CalendarDate { year: 2026, month: 1, day: 1 };

/// Retires next year with 200'000 in the pillar 3a and as much outside, no inflation, no return.
fn worker() -> FinancialPlan {
    let mut plan = create_empty_plan(2026);
    let a = &mut plan.assumptions;
    a.retirement_year = 2027.0;
    a.retirement_year_assumed = false;
    a.monthly_net_salary = 8_000.0;
    a.salary_payments_per_year = 12.0;
    a.withdrawal_rate = 0.04;
    a.inflation = 0.0;
    a.ahv_monthly = Some(0.0);
    a.pension_fund_monthly = Some(0.0);
    a.canton = Some("ZH".to_owned());
    plan.assets = vec![
        asset("3a", "3a", AssetCategory::Pillar3a, 200_000.0, 0.0, 0.0),
        asset("etf", "ETF", AssetCategory::Free, 200_000.0, 0.0, 0.0),
    ];
    plan
}

#[test]
fn the_amounts_of_the_federal_calculator() {
    let tax = |key, amount| capital_tax(amount, Canton::from_key(key), 1);
    assert_close(tax("ZH", 100_000.0), 4_817.0, 6);
    assert_close(tax("ZG", 250_000.0), 11_253.0, 6);
    // Halfway between two amounts, below the first and above the last.
    assert_close(tax("ZH", 125_000.0), (4_817.0 + 7_835.0) / 2.0, 6);
    assert_close(tax("ZH", 5_000.0), 214.0, 6);
    assert!(tax("ZH", 4_000_000.0) > tax("ZH", 3_000_000.0));
    assert_eq!(tax("ZH", 0.0), 0.0);
    assert_eq!(Canton::from_key("XX"), None);
}

#[test]
fn every_canton_taxes_more_the_more_is_drawn_and_less_if_spread() {
    let mut keys: Vec<_> = CANTONS.iter().map(|c| c.key).collect();
    keys.sort_unstable();
    keys.dedup();
    assert_eq!(keys.len(), 26);
    for canton in CANTONS.iter().map(Some).chain([None]) {
        let mut before = -1.0;
        for step in 1..=60 {
            let amount = f64::from(step) * 25_000.0;
            let tax = capital_tax(amount, canton, 1);
            assert!(tax > before && tax < amount * 0.2, "{canton:?} {amount}");
            assert!(capital_tax(amount, canton, 3) <= tax * 1.01, "{canton:?} {amount}");
            before = tax;
        }
    }
}

#[test]
fn the_tax_lowers_the_income_from_the_wealth_but_not_the_wealth_shown() {
    let plan = worker();
    let summary = evaluate_plan(&plan, JANUARY).summary;
    let tax = summary.pension.payout_tax.unwrap();
    assert_close(tax.capital, 200_000.0, 4);
    assert_close(tax.tax, 11_141.0, 4);
    // With inflation the page shows both: the money of that year and what it is worth today.
    let mut dearer = plan.clone();
    dearer.assumptions.inflation = 0.02;
    let pension = evaluate_plan(&dearer, JANUARY).summary.pension;
    let years = dearer.assumptions.retirement_year() - dearer.assumptions.current_year();
    assert_close(pension.payout_tax.unwrap().capital * 1.02_f64.powi(years), pension.pillar3a_nominal, 4);
    assert!(years > 0 && pension.pillar3a_nominal > pension.payout_tax.unwrap().capital);
    assert_close(summary.pension.own_monthly, (400_000.0 - 11_141.0) * 0.04 / 12.0, 4);
    assert_close(summary.wealth.at_retirement_real, 400_000.0, 4);

    let mut spread = plan.clone();
    spread.assumptions.pillar3a_payout_years = Some(2.0);
    let less = evaluate_plan(&spread, JANUARY).summary.pension.payout_tax.unwrap();
    assert_close(less.tax, 2.0 * 4_817.0, 4);
    assert_close(tax.saved_over(&plan.assumptions, 2), 11_141.0 - 9_634.0, 4);

    let mut without = plan;
    without.assets.remove(0);
    assert_eq!(evaluate_plan(&without, JANUARY).summary.pension.payout_tax, None);
}

#[test]
fn canton_and_years_are_checked_and_left_out_of_the_file_if_not_chosen() {
    let mut plan = worker();
    assert!(validate_plan(&plan).is_ok());
    plan.assumptions.canton = Some("XX".to_owned());
    assert!(validate_plan(&plan).is_err());
    plan.assumptions.canton = None;
    for (years, valid) in [(1.0, true), (5.0, true), (0.0, false), (6.0, false), (2.5, false)] {
        plan.assumptions.pillar3a_payout_years = Some(years);
        assert_eq!(validate_plan(&plan).is_ok(), valid, "{years}");
    }
    plan.assumptions.pillar3a_payout_years = None;
    let json = serde_json::to_string(&plan).unwrap();
    assert!(!json.contains("canton") && !json.contains("pillar3aPayoutYears"));
}
