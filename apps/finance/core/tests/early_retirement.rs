mod common;

use common::{assert_close, asset};
use finanzapp_core::drawdown::pensions_monthly;
use finanzapp_core::*;

const JANUARY: CalendarDate = CalendarDate { year: 2026, month: 1, day: 1 };

/// Retires next year at `age` with `wealth`; AHV 2'400 (13 times: 2'600 a month) and PK 1'000,
/// a need of 5'000, no inflation.
fn worker(age: i32, wealth: f64) -> FinancialPlan {
    let mut plan = create_empty_plan(2026);
    let a = &mut plan.assumptions;
    a.birth_year = Some(f64::from(2027 - age));
    a.retirement_year = 2027.0;
    a.retirement_year_assumed = false;
    a.monthly_net_salary = 6_250.0;
    a.salary_payments_per_year = 12.0;
    a.target_replacement_rate = 0.8;
    a.withdrawal_rate = 0.04;
    a.inflation = 0.0;
    a.ahv_monthly = Some(2_400.0);
    a.pension_fund_monthly = Some(1_000.0);
    plan.assets = vec![asset("etf", "ETF", AssetCategory::Free, wealth, 0.0, 0.05)];
    plan
}

fn pension(plan: &FinancialPlan) -> summary::PensionSummary {
    evaluate_plan(plan, JANUARY).summary.pension
}

#[test]
fn from_65_on_and_without_a_birth_year_nothing_is_missing() {
    let mut without = worker(60, 300_000.0);
    without.assumptions.birth_year = None;
    for plan in [worker(65, 300_000.0), worker(68, 300_000.0), without] {
        let p = pension(&plan);
        assert_eq!(p.bridge, None);
        assert_close(p.total_monthly, 3_600.0 + 1_000.0, 6);
        assert_close(p.missing_capital_real, 400.0 * 12.0 / 0.04, 4);
    }
}

#[test]
fn before_65_the_wealth_replaces_the_ahv() {
    // Five years of 2'600 a month: 156'000. The rest pays 4 % a year.
    let p = pension(&worker(60, 456_000.0));
    let bridge = p.bridge.clone().unwrap();
    assert_eq!((bridge.until_year, bridge.years, bridge.is_enough), (2032, 5, true));
    assert_close(bridge.capital, 156_000.0, 6);
    assert_close(p.own_monthly, 1_000.0, 6);
    assert_close(p.total_monthly, 4_600.0, 6);
    assert_close(p.total_annual, 4_600.0 * 12.0, 6);
    assert_close(p.missing_capital_real, 120_000.0, 4);
}

#[test]
fn too_little_for_the_years_until_65_decides_what_one_lives_on() {
    // 60'000 over five years: 1'000 a month on top of the PK.
    let p = pension(&worker(60, 60_000.0));
    assert!(!p.bridge.clone().unwrap().is_enough);
    assert_close(p.total_monthly, 2_000.0, 6);
    assert_close(p.own_monthly, 0.0, 6);
    // Until 65 up to 3'600, and 1'400 more for good.
    assert_close(p.missing_capital_real, 156_000.0 + 420_000.0 - 60_000.0, 4);
}

#[test]
fn the_missing_wealth_closes_the_gap_exactly() {
    for (age, wealth) in [(50, 0.0), (55, 100_000.0), (60, 60_000.0), (63, 300_000.0)] {
        let missing = pension(&worker(age, wealth)).missing_capital_real;
        assert!(missing > 0.0);
        assert_close(pension(&worker(age, wealth + missing)).surplus_monthly, 0.0, 4);
    }
}

#[test]
fn before_58_the_pension_fund_waits_until_60() {
    // At 55: five years without 3'600 and five without 2'600.
    let bridge = pension(&worker(55, 1_000_000.0)).bridge.unwrap();
    assert_close(bridge.capital, 12.0 * 5.0 * (3_600.0 + 2_600.0), 6);
    // Little wealth is spread over the years with the least, here 60'000 over the first five.
    assert_close(pension(&worker(55, 60_000.0)).total_monthly, 1_000.0, 6);
    // At 58 it pays at once.
    let bridge = pension(&worker(58, 1_000_000.0)).bridge.unwrap();
    assert_close(bridge.capital, 12.0 * 7.0 * 2_600.0, 6);
}

#[test]
fn stopping_earlier_never_looks_better() {
    for estimated in [false, true] {
        let totals: Vec<f64> = (45..=66)
            .map(|age| {
                let mut plan = worker(age, 700_000.0);
                if estimated {
                    plan.assumptions.ahv_monthly = None;
                    plan.assumptions.pension_fund_monthly = None;
                }
                pension(&plan).total_monthly
            })
            .collect();
        assert!(totals.windows(2).all(|w| w[0] <= w[1] + 1e-6), "{totals:?}");
    }
}

#[test]
fn the_estimate_of_the_pension_fund_is_lower_for_every_early_year() {
    let estimate = |age: i32| {
        let mut plan = worker(age, 0.0);
        plan.assumptions.pension_fund_monthly = None;
        pension(&plan).pensions.pension_fund_monthly
    };
    assert_close(estimate(62), estimate(65) * 0.94f64.powi(3), 6);
    assert_close(estimate(70), estimate(65), 6);
}

/// Retired at 62 (2026), 1'000 from the PK and 3'000 from the wealth, AHV from 2029 on.
fn retired() -> FinancialPlan {
    let mut plan = worker(63, 500_000.0);
    let a = &mut plan.assumptions;
    a.retirement_year = 2026.0;
    a.phase = Phase::Retired;
    a.ahv_starts_later = true;
    a.monthly_withdrawal = Some(3_000.0);
    plan
}

#[test]
fn in_retirement_the_withdrawal_falls_when_the_ahv_starts() {
    let plan = retired();
    let d = evaluate_plan(&plan, JANUARY).drawdown.unwrap();
    assert_eq!(d.ahv_to_come, Some((2029, 2_600.0)));
    assert_close(d.need_monthly, 4_000.0, 6);
    let withdrawn: Vec<f64> = d.rows.iter().take(5).map(|r| r.flows.unwrap().withdrawal / 12.0).collect();
    for (actual, expected) in withdrawn.iter().zip([3_000.0, 3_000.0, 3_000.0, 400.0, 400.0]) {
        assert_close(*actual, expected, 6);
    }
    // At 65 the note is history, and the pension counts.
    let mut later = plan.clone();
    later.assumptions.current_year = 2029.0;
    assert_close(pensions_monthly(&later.assumptions, 0.0), 3_600.0, 6);
    // Paid already: as before.
    let mut paid = plan;
    paid.assumptions.ahv_starts_later = false;
    assert_close(pensions_monthly(&paid.assumptions, 0.0), 3_600.0, 6);
}

#[test]
fn retiring_before_65_leaves_the_ahv_for_later() {
    let mut plan = worker(60, 500_000.0);
    plan.assumptions.current_year = 2027.0;
    retire(&mut plan);
    let a = &plan.assumptions;
    assert!(a.ahv_starts_later);
    assert_eq!(a.monthly_withdrawal, Some(4_000.0));
    let mut plan = worker(65, 500_000.0);
    plan.assumptions.current_year = 2027.0;
    retire(&mut plan);
    assert!(!plan.assumptions.ahv_starts_later);
    // Not in the files of others.
    let json = serde_json::to_value(&plan.assumptions).unwrap();
    assert!(json.get("ahvStartsLater").is_none());
}
