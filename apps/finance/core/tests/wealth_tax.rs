mod common;

use common::{assert_close, asset};
use finanzapp_core::capital_tax::{CANTONS, Canton};
use finanzapp_core::likelihood::{all_runs, likelihood};
use finanzapp_core::wealth_tax::{wealth_tax, wealth_tax_today, yearly_wealth_tax};
use finanzapp_core::*;

const JANUARY: CalendarDate = CalendarDate { year: 2026, month: 1, day: 1 };

/// Ten years to go, half of the wealth in the pillar 3a.
fn worker() -> FinancialPlan {
    let mut plan = create_empty_plan(2026);
    let a = &mut plan.assumptions;
    a.retirement_year = 2036.0;
    a.retirement_year_assumed = false;
    a.monthly_net_salary = 8_000.0;
    a.canton = Some("ZH".to_owned());
    a.wealth_tax_from_wealth = true;
    plan.assets = vec![
        asset("3a", "3a", AssetCategory::Pillar3a, 500_000.0, 0.0, 0.0),
        asset("etf", "ETF", AssetCategory::Free, 400_000.0, 0.0, 0.0),
        asset("cash", "Notgroschen", AssetCategory::Cash, 100_000.0, 0.0, 0.0),
    ];
    plan
}

fn without(plan: &FinancialPlan) -> FinancialPlan {
    let mut plan = plan.clone();
    plan.assumptions.wealth_tax_from_wealth = false;
    plan
}

#[test]
fn the_amounts_of_the_federal_calculator() {
    let tax = |key, wealth| wealth_tax(wealth, Canton::from_key(key));
    assert_close(tax("ZH", 500_000.0), 639.0, 6);
    assert_close(tax("VD", 1_000_000.0), 6_391.0, 6);
    assert_close(tax("ZH", 450_000.0), (425.0 + 639.0) / 2.0, 6);
    assert_eq!(tax("ZG", 200_000.0), 0.0);
    assert_eq!(tax("ZH", 0.0), 0.0);
    for canton in CANTONS.iter().map(Some).chain([None]) {
        let mut before = 0.0;
        for wealth in [50_000.0, 130_000.0, 420_000.0, 900_000.0, 4_000_000.0, 20_000_000.0] {
            let tax = wealth_tax(wealth, canton);
            assert!(tax >= before && tax < wealth * 0.01, "{canton:?} {wealth}");
            before = tax;
        }
    }
}

#[test]
fn it_is_paid_every_year_out_of_what_is_freely_invested() {
    let mut plan = worker();
    plan.assumptions.inflation = 0.0;
    assert_eq!(wealth_tax_today(&plan), Some(639.0));
    let rows = project_wealth(&plan, JANUARY).rows;
    // Nothing for what is left of the current year.
    assert_eq!((rows[0].wealth_tax, rows[0].total), (0.0, 1_000_000.0));
    assert_close(rows[1].wealth_tax, 639.0, 6);
    assert_close(rows[1].balances["etf"], 399_361.0, 6);
    assert_eq!((rows[1].balances["3a"], rows[1].balances["cash"]), (500_000.0, 100_000.0));
    let paid: f64 = rows.iter().map(|r| r.wealth_tax).sum();
    assert_close(rows.last().unwrap().total, 1_000_000.0 - paid, 6);
    // Without later contributions every year already knows the end.
    for row in &rows {
        assert_close(row.goal_progress, 1.0, 9);
    }

    plan.assets.retain(|a| a.category == AssetCategory::Cash);
    plan.assets[0].balance = 500_000.0;
    assert_close(project_wealth(&plan, JANUARY).rows[1].balances["cash"], 499_361.0, 6);
    plan.assets.clear();
    assert_eq!(project_wealth(&plan, JANUARY).rows[1].total, 0.0);
}

#[test]
fn the_brackets_follow_the_prices() {
    let mut plan = worker();
    plan.assumptions.inflation = 0.02;
    for a in &mut plan.assets {
        a.expected_return = 0.02;
    }
    let rows = project_wealth(&plan, JANUARY).rows;
    assert_close(rows[1].wealth_tax, 639.0 * 1.02, 6);
}

#[test]
fn it_lowers_every_result_of_working_life_and_none_in_retirement() {
    let mut plan = worker();
    plan.assets[1].expected_return = 0.05;
    let wealth = |plan: &FinancialPlan| evaluate_plan(plan, JANUARY).summary.wealth.at_retirement_nominal;
    assert!(wealth(&plan) < wealth(&without(&plan)));
    let (with, free) = (all_runs(&plan, JANUARY).unwrap(), all_runs(&without(&plan), JANUARY).unwrap());
    assert!(with.at_retirement.unwrap().iter().zip(free.at_retirement.unwrap()).all(|(a, b)| *a < b));
    // The middle of the runs stays close to the projection.
    let row = project_wealth(&plan, JANUARY);
    let real = row.target_wealth / (1.0 + plan.assumptions.inflation).powi(10);
    let middle = likelihood(&plan, JANUARY).unwrap().at_retirement.unwrap().middle;
    assert!((middle / real - 1.0).abs() < 0.02, "{middle} {real}");

    plan.assumptions.phase = Phase::Retired;
    plan.assumptions.birth_year = Some(1958.0);
    plan.assumptions.monthly_withdrawal = Some(1_000.0);
    assert_eq!(wealth_tax_today(&plan), None);
    assert_eq!(evaluate_plan(&plan, JANUARY).drawdown, evaluate_plan(&without(&plan), JANUARY).drawdown);
}

#[test]
fn saving_what_is_missing_closes_the_gap_after_tax() {
    let mut plan = worker();
    plan.assets[1].expected_return = 0.05;
    plan.assets[1].balance = 100_000.0;
    plan.assets[1].monthly_contribution = 100.0;
    plan.assumptions.target_replacement_rate = 1.0;
    // The extra saving counts from next year on.
    let december = CalendarDate { year: 2026, month: 12, day: 1 };
    let extra = evaluate_plan(&plan, december).summary.pension.extra_monthly_saving.unwrap();
    plan.assets[1].monthly_contribution += extra;
    let coverage = evaluate_plan(&plan, december).summary.pension.coverage;
    assert!((1.0..1.02).contains(&coverage), "{coverage}");
}

#[test]
fn it_is_left_out_of_the_file_if_not_chosen() {
    let json = |plan: &FinancialPlan| serde_json::to_string(plan).unwrap();
    assert!(json(&worker()).contains("\"wealthTaxFromWealth\":true"));
    assert!(!json(&without(&worker())).contains("wealthTax"));
}

#[test]
fn the_tax_of_every_year_until_retirement() {
    let mut plan = worker();
    plan.assumptions.inflation = 0.02;
    plan.assets[1].expected_return = 0.05;
    plan.assets[1].monthly_contribution = 1_000.0;
    let projection = project_wealth(&plan, JANUARY);
    let years = yearly_wealth_tax(&plan, &projection);
    assert_eq!((years[0].year, years.last().unwrap().year), (2026, 2035));
    // The same as what is deducted, from next year on.
    for (year, row) in years.iter().zip(&projection.rows).skip(1) {
        assert_eq!(year.year, row.year);
        assert_close(year.tax, row.wealth_tax, 6);
        assert!(year.tax_real < year.tax);
    }
    // The pillar 3a is free of it.
    assert_close(years[0].taxed, 512_000.0, 6);

    // Paid out of the salary it is there, too, on a little more wealth.
    let plan = without(&plan);
    let salary = yearly_wealth_tax(&plan, &project_wealth(&plan, JANUARY));
    assert_close(salary[0].tax, years[0].tax, 6);
    assert!(salary.last().unwrap().tax > years.last().unwrap().tax);
}
