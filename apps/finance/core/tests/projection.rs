mod common;

use common::{assert_close, asset, snapshot};
use finanzapp_core::*;

fn simple_plan() -> FinancialPlan {
    FinancialPlan {
        assumptions: Assumptions {
            current_year: 2026.0,
            retirement_year: 2029.0,
            retirement_year_assumed: false,
            monthly_net_salary: 5000.0,
            salary_payments_per_year: 12.0,
            withdrawal_rate: 0.04,
            inflation: 0.0,
            ahv_monthly: Some(1500.0),
            pension_fund_monthly: Some(1000.0),
            without_pension_fund: false,
            full_career: false,
            contributions_grow_with_inflation: false,
            emergency_fund_grows_with_inflation: false,
            target_replacement_rate: 0.8,
            phase: finanzapp_core::Phase::Working,
            birth_year: None,
            monthly_withdrawal: None,
            withdrawal_stays_same: false,
            ahv_starts_later: false,
            wealth_tax_from_wealth: false,
            canton: None,
            pillar3a_payout_years: None,
            monthly_need: None,
            plan_until_age: None,
        },
        assets: vec![
            asset("a", "A", AssetCategory::Free, 1000.0, 100.0, 0.1),
            asset("cash", "Notgroschen", AssetCategory::Cash, 1000.0, 0.0, 0.0),
        ],
        history: vec![],
    }
}

/// December 2026: one contribution month left.
const AS_OF: CalendarDate = CalendarDate { year: 2026, month: 12, day: 1 };

#[test]
fn remaining_months_count_the_running_month() {
    assert_eq!(remaining_contribution_months(CalendarDate::new(2026, 1, 1), 2026), 12);
    assert_eq!(remaining_contribution_months(CalendarDate::new(2026, 11, 1), 2026), 2);
    assert_eq!(remaining_contribution_months(CalendarDate::new(2026, 12, 1), 2026), 1);
}

#[test]
fn remaining_months_outside_the_current_year() {
    assert_eq!(remaining_contribution_months(CalendarDate::new(2025, 6, 1), 2026), 12);
    assert_eq!(remaining_contribution_months(CalendarDate::new(2027, 6, 1), 2026), 0);
}

#[test]
fn starts_at_the_current_year_and_ends_before_retirement() {
    let projection = evaluate_plan(&simple_plan(), AS_OF).projection;
    let rows: Vec<_> = projection.rows.iter().map(|r| (r.year, r.kind)).collect();
    assert_eq!(rows, vec![(2026, RowKind::Estimate), (2027, RowKind::Forecast), (2028, RowKind::Forecast)]);
}

#[test]
fn compounds_and_adds_annual_contributions() {
    let projection = evaluate_plan(&simple_plan(), AS_OF).projection;
    let balances: Vec<f64> = projection.rows.iter().map(|r| r.balances["a"]).collect();
    assert_eq!(balances[0], 1100.0);
    assert_close(balances[1], 1100.0 * 1.1 + 1200.0, 10);
    assert_close(balances[2], (1100.0 * 1.1 + 1200.0) * 1.1 + 1200.0, 10);
    assert_close(projection.target_wealth, balances[2] + 1000.0, 10);
}

#[test]
fn passes_all_integrity_checks() {
    let checks = evaluate_plan(&simple_plan(), AS_OF).checks;
    let failed: Vec<_> = checks.iter().filter(|c| c.kind == CheckKind::Integrity && !c.passed).collect();
    assert!(failed.is_empty(), "{failed:?}");
}

#[test]
fn treats_assets_missing_in_a_snapshot_as_zero() {
    let mut plan = simple_plan();
    plan.history = vec![snapshot(2025, &[], &[])];
    let row = &evaluate_plan(&plan, AS_OF).projection.rows[0];
    assert_eq!(row.balances, common::amounts(&[("a", 0.0), ("cash", 0.0)]));
}

#[test]
fn reports_an_unmet_pension_goal() {
    let mut plan = simple_plan();
    plan.assumptions.ahv_monthly = Some(0.0);
    plan.assumptions.pension_fund_monthly = Some(0.0);
    let checks = evaluate_plan(&plan, AS_OF).checks;
    assert!(!checks.iter().find(|c| c.id == "pension-gap-closed").unwrap().passed);
}

#[test]
fn empty_plan_evaluates_to_zero_and_passes_all_checks() {
    let evaluation = evaluate_plan(&create_empty_plan(2026), CalendarDate::new(2026, 11, 1));
    assert_eq!(evaluation.projection.rows.len(), 30);
    assert_eq!(evaluation.projection.target_wealth, 0.0);
    assert_eq!(evaluation.summary.wealth.current, 0.0);
    assert_eq!(evaluation.summary.savings.rate, 0.0);
    assert!(evaluation.checks.iter().all(|c| c.passed));
}

#[test]
fn separates_invested_assets_from_the_cash_reserve() {
    let mut plan = simple_plan();
    plan.assets.push(asset("p", "3a", AssetCategory::Pillar3a, 500.0, 0.0, 0.0));
    let wealth = evaluate_plan(&plan, AS_OF).summary.wealth;
    assert_eq!(wealth.current, 2500.0); // 1'000 + 500 + cash 1'000
    assert_eq!(wealth.current_invested, 1500.0);
    assert_eq!(wealth.current_excluding_pillar3a, 2000.0);
    assert_eq!(wealth.current_free_invested, 1000.0);
}

/// AHV and PK together as share of the salary, all of it from the PK.
fn with_state_pension(rate: f64) -> FinancialPlan {
    let mut plan = simple_plan();
    plan.assumptions.ahv_monthly = Some(0.0);
    plan.assumptions.pension_fund_monthly = Some(rate * plan.assumptions.monthly_net_salary);
    plan
}

#[test]
fn reports_the_missing_capital_that_would_close_the_gap() {
    let pension = evaluate_plan(&with_state_pension(0.0), AS_OF).summary.pension;
    assert!(!pension.gap_closed);
    // the monthly gap, as a yearly amount, divided by the withdrawal rate
    assert_close(pension.missing_capital_real, -pension.surplus_monthly * 12.0 / 0.04, 6);
}

#[test]
fn has_no_missing_capital_when_the_gap_is_closed() {
    let pension = evaluate_plan(&with_state_pension(1.0), AS_OF).summary.pension;
    assert!(pension.gap_closed);
    assert_eq!(pension.missing_capital_real, 0.0);
    assert_eq!(pension.extra_monthly_saving, None);
    assert!(pension.coverage >= 1.0);
}

#[test]
fn the_extra_monthly_saving_closes_the_gap() {
    let mut plan = with_state_pension(0.0);
    let pension = evaluate_plan(&plan, AS_OF).summary.pension;
    assert_close(pension.coverage, pension.total_monthly / pension.required_monthly, 9);
    assert_eq!(pension.saving_return, 0.1); // the only invested asset
    let extra = pension.extra_monthly_saving.expect("a gap with years left");
    plan.assets[0].monthly_contribution += extra;
    // Saving the extra amount from next year on covers the need exactly; this year's
    // remaining month comes on top (large here: a gap of 3 years' savings is huge).
    let closed = evaluate_plan(&plan, AS_OF).summary.pension;
    assert!(closed.gap_closed);
    let this_year = extra * 1.1f64.powi(2) * 0.04 / 12.0;
    assert_close(closed.surplus_monthly, this_year, 6);
}

#[test]
fn projects_unit_prices_to_retirement() {
    let summary = evaluate_plan(&common::test_plan(), CalendarDate::new(2026, 12, 1)).summary;
    let krypto = summary.assets.iter().find(|a| a.asset_id == "krypto").unwrap();
    assert_close(krypto.unit_price_at_retirement.unwrap(), 80_000.0 * 1.1f64.powi(30), 6);
    assert_eq!(summary.assets[0].unit_price_at_retirement, None);
}

#[test]
fn ahv_estimate_follows_the_ahv_formula() {
    use finanzapp_core::pensions::*;
    assert_eq!(ahv_pension_for_income(0.0, 2026), 1260.0);
    assert_close(ahv_pension_for_income(15_120.0, 2026), 1260.0, 6);
    assert_close(ahv_pension_for_income(45_360.0, 2026), 1915.2, 6);
    assert_close(ahv_pension_for_income(90_720.0, 2026), 2520.0, 6);
    assert_eq!(ahv_pension_for_income(200_000.0, 2026), 2520.0);
    assert_eq!(ahv_pension_for_income(0.0, 2027), 1280.0);
    assert_close(ahv_pension_for_income(92_160.0, 2027), 2560.0, 6);
    assert_eq!(ahv_pension_for_income(200_000.0, 2027), 2560.0);
}

#[test]
fn yearly_limits_apply_from_their_year_and_the_last_ones_stay() {
    use finanzapp_core::yearly_limits::*;
    let max = |year| limits_of(year).pillar3a_max;
    assert_eq!([2020, 2025, 2026, 2027, 2040].map(max), [7258.0, 7258.0, 7258.0, 7373.0, 7373.0]);
    // By law the 3a maximum is 8 % of 72 lowest AHV pensions; catches typing errors.
    for limits in YEARLY_LIMITS {
        assert_eq!(limits.pillar3a_max, (limits.ahv_min_monthly * 72.0 * 0.08).round());
    }
    assert_eq!(limits_of(2026).pillar3a_max_without_pension_fund(0.0), 36_288.0);
    assert_eq!(limits_of(2027).pillar3a_max_without_pension_fund(500_000.0), 36_864.0);
}

#[test]
fn counts_13_ahv_and_12_pk_pensions_and_the_13th_salary_in_the_need() {
    let mut plan = simple_plan();
    plan.assumptions.salary_payments_per_year = 13.0;
    let pension = evaluate_plan(&plan, AS_OF).summary.pension;
    assert_close(pension.state_monthly, 1500.0 * 13.0 / 12.0 + 1000.0, 9);
    assert_close(pension.total_annual, pension.own_monthly * 12.0 + 1500.0 * 13.0 + 1000.0 * 12.0, 9);
    assert_close(pension.required_monthly, 5000.0 * 13.0 / 12.0 * 0.8, 9);
}

#[test]
fn estimates_missing_pensions_from_the_salary_with_gaps() {
    let mut plan = simple_plan();
    plan.assumptions.ahv_monthly = None;
    plan.assumptions.pension_fund_monthly = None;
    let pensions = evaluate_plan(&plan, AS_OF).summary.pension.pensions;
    assert!(pensions.ahv_estimated && pensions.pension_fund_estimated);
    // 5'000 × 12 net ≈ 68'966 gross: 1'310.40 + 8/600 × 68'966, less 15 % for gaps
    assert_close(pensions.ahv_monthly, 0.85 * (1310.4 + 8.0 / 600.0 * (60_000.0 / 0.87)), 6);
    assert_close(pensions.pension_fund_monthly, 0.85 * 1250.0, 9);
}

#[test]
fn with_a_full_career_the_estimates_count_in_full() {
    let mut plan = simple_plan();
    plan.assumptions.ahv_monthly = None;
    plan.assumptions.pension_fund_monthly = None;
    plan.assumptions.full_career = true;
    let pensions = evaluate_plan(&plan, AS_OF).summary.pension.pensions;
    assert_close(pensions.ahv_monthly, 1310.4 + 8.0 / 600.0 * (60_000.0 / 0.87), 6);
    assert_close(pensions.pension_fund_monthly, 1250.0, 9);
}

#[test]
fn entered_pensions_are_not_lowered() {
    let pensions = evaluate_plan(&simple_plan(), AS_OF).summary.pension.pensions;
    assert_eq!((pensions.ahv_monthly, pensions.pension_fund_monthly), (1500.0, 1000.0));
}

#[test]
fn without_a_pension_fund_no_pk_pension_is_estimated() {
    let mut plan = simple_plan();
    plan.assumptions.without_pension_fund = true;
    assert_eq!(evaluate_plan(&plan, AS_OF).summary.pension.pensions.pension_fund_monthly, 1000.0); // as entered
    plan.assumptions.pension_fund_monthly = None;
    assert_eq!(evaluate_plan(&plan, AS_OF).summary.pension.pensions.pension_fund_monthly, 0.0);
}

#[test]
fn files_with_the_former_gaps_option_still_open() {
    let a = simple_plan().assumptions;
    let mut json = serde_json::to_value(&a).unwrap();
    assert!(json.get("withoutPensionFund").is_none() && json.get("fullCareer").is_none());
    json["careerGaps"] = true.into();
    assert_eq!(serde_json::from_value::<Assumptions>(json).unwrap(), a);
}

#[test]
fn the_pk_pension_from_the_pk_ausweis_counts_in_todays_money() {
    let mut plan = simple_plan();
    plan.assumptions.inflation = 0.02;
    let pensions = evaluate_plan(&plan, AS_OF).summary.pension.pensions;
    // 1'000 in francs of 2029, three years of inflation ahead.
    assert_eq!(pensions.pension_fund_at_retirement, 1000.0);
    assert_close(pensions.pension_fund_monthly, 1000.0 / 1.02f64.powi(3), 9);
    // The AHV keeps its value: it follows prices and wages.
    assert_eq!(pensions.ahv_monthly, 1500.0);
    // The estimate stands for a PK-Ausweis figure and is converted the same way.
    plan.assumptions.pension_fund_monthly = None;
    let estimated = evaluate_plan(&plan, AS_OF).summary.pension.pensions;
    assert_close(estimated.pension_fund_at_retirement, 0.85 * 1250.0, 9);
    assert_close(estimated.pension_fund_monthly, 0.85 * 1250.0 / 1.02f64.powi(3), 9);
}

#[test]
fn cash_stays_a_reserve_and_pays_no_pension() {
    let mut plan = simple_plan();
    let with_cash = evaluate_plan(&plan, AS_OF).summary;
    plan.assets[1].balance = 0.0;
    let without = evaluate_plan(&plan, AS_OF).summary;
    assert_close(with_cash.wealth.at_retirement_nominal - without.wealth.at_retirement_nominal, 1000.0, 9);
    assert_eq!(with_cash.pension.own_monthly, without.pension.own_monthly);
}

#[test]
fn contributions_can_rise_with_inflation() {
    let mut plan = simple_plan();
    plan.assumptions.inflation = 0.02;
    let flat = evaluate_plan(&plan, AS_OF).projection;
    plan.assumptions.contributions_grow_with_inflation = true;
    let indexed = evaluate_plan(&plan, AS_OF);
    // The current year is unchanged; next year's contributions are 2 % higher, the year after 4.04 %.
    assert_eq!(indexed.projection.rows[0].total, flat.rows[0].total);
    assert_close(indexed.projection.rows[1].total - flat.rows[1].total, 1200.0 * 0.02, 9);
    let second = 1200.0 * 0.02 * 1.1 + 1200.0 * (1.02f64.powi(2) - 1.0);
    assert_close(indexed.projection.rows[2].total - flat.rows[2].total, second, 9);
    assert!(indexed.checks.iter().all(|c| c.kind != CheckKind::Integrity || c.passed));
}

#[test]
fn the_emergency_fund_can_keep_up_with_inflation() {
    let mut plan = simple_plan();
    plan.assumptions.inflation = 0.02;
    plan.assets[1].expected_return = 0.005;
    let before = evaluate_plan(&plan, AS_OF);
    plan.assumptions.emergency_fund_grows_with_inflation = true;
    let after = evaluate_plan(&plan, AS_OF);
    let cash: Vec<f64> = after.projection.rows.iter().map(|r| r.cash).collect();
    assert_close(cash[0], 1000.0, 9);
    assert_close(cash[1], 1020.0, 9);
    assert_close(cash[2], 1040.4, 9);
    // Interest is a return, the rest is paid in: 5 and 15 of the 20 in 2027.
    let growth = yearly_growth(&plan, &after.projection);
    assert_close(growth[0].savings, 1200.0 + 15.0, 9);
    assert_close(growth[0].returns, 110.0 + 5.0, 9);
    // It pays no pension, and everything else stays the same.
    assert_close(after.summary.pension.total_monthly, before.summary.pension.total_monthly, 9);
    assert_close(after.projection.rows[2].invested, before.projection.rows[2].invested, 9);
    assert!(after.checks.iter().all(|c| c.kind != CheckKind::Integrity || c.passed));

    // Interest above inflation stays in the fund.
    plan.assets[1].expected_return = 0.03;
    assert_close(evaluate_plan(&plan, AS_OF).projection.rows[1].cash, 1030.0, 9);
}

#[test]
fn the_choice_for_the_emergency_fund_is_only_in_the_file_when_it_is_on() {
    let mut plan = simple_plan();
    let key = "emergencyFundGrowsWithInflation";
    assert!(serde_json::to_value(&plan).unwrap()["assumptions"].get(key).is_none());
    plan.assumptions.emergency_fund_grows_with_inflation = true;
    let json = serde_json::to_value(&plan).unwrap();
    assert_eq!(json["assumptions"][key], true);
    assert_eq!(serde_json::from_value::<FinancialPlan>(json).unwrap(), plan);
}

#[test]
fn growth_is_split_into_savings_and_returns() {
    let mut plan = simple_plan();
    plan.history = vec![
        snapshot(2024, &[("a", 500.0), ("cash", 1000.0)], &[("a", 300.0)]),
        snapshot(2025, &[("a", 700.0), ("cash", 1000.0)], &[("a", 250.0)]),
    ];
    let projection = evaluate_plan(&plan, AS_OF).projection;
    let growth = yearly_growth(&plan, &projection);
    // 2024 has no year before it.
    assert_eq!(growth.iter().map(|g| g.year).collect::<Vec<_>>(), vec![2025, 2026, 2027, 2028]);
    // A past year takes what was really paid in: +200, of which 250 paid in.
    assert_close(growth[0].savings, 250.0, 6);
    assert_close(growth[0].returns, -50.0, 6);
    assert_eq!(growth[0].savings_share(), None);
    // A forecast year: 10 % on asset a at the end of 2026 (1100).
    assert_close(growth[2].savings, 1200.0, 6);
    assert_close(growth[2].returns, 110.0, 6);
    assert_close(growth[2].savings_share().unwrap(), 1200.0 / 1310.0, 6);
    for (g, row) in growth.iter().zip(&projection.rows[1..]) {
        assert_close(g.savings + g.returns, row.total_change, 6);
    }
}

#[test]
fn growth_needs_the_year_before() {
    let mut plan = simple_plan();
    plan.history = vec![snapshot(2023, &[("a", 500.0)], &[])];
    let growth = yearly_growth(&plan, &evaluate_plan(&plan, AS_OF).projection);
    assert_eq!(growth.iter().map(|g| g.year).collect::<Vec<_>>(), vec![2027, 2028]);
}

#[test]
fn returns_lead_only_from_the_year_they_stay_ahead() {
    let year = |year, savings, returns| YearGrowth { year, kind: RowKind::Forecast, savings, returns };
    assert_eq!(returns_lead_from(&[year(2027, 10.0, 5.0), year(2028, 10.0, 11.0), year(2029, 10.0, 12.0)]), Some(2028));
    assert_eq!(returns_lead_from(&[year(2027, 10.0, 11.0), year(2028, 10.0, 9.0)]), None);
    assert_eq!(returns_lead_from(&[]), None);
}

#[test]
fn the_year_a_share_of_the_goal_is_reached() {
    let projection = evaluate_plan(&simple_plan(), AS_OF).projection;
    let progress: Vec<f64> = projection.rows.iter().map(|r| r.goal_progress).collect();
    assert!(progress[0] < progress[1] && progress[1] < 1.0);
    assert_eq!(goal_reached_in(&projection, progress[0]), Some(2026));
    assert_eq!(goal_reached_in(&projection, progress[1]), Some(2027));
    assert_eq!(goal_reached_in(&projection, progress[1] + 0.001), Some(2028));
    assert_eq!(goal_reached_in(&projection, 1.1), None);
}

#[test]
fn halfway_lies_between_this_year_and_the_last_before_retirement() {
    let mut projection = evaluate_plan(&simple_plan(), AS_OF).projection;
    let last = projection.rows.last().unwrap().year;
    assert_eq!(halfway_year(&projection), Some(2026 + (last - 2026) / 2));
    projection.rows.retain(|r| r.year <= 2028);
    assert_eq!(halfway_year(&projection), Some(2027));
    projection.rows.retain(|r| r.year <= 2027);
    assert_eq!(halfway_year(&projection), None);
}

#[test]
fn quarters_lie_apart_from_this_year_the_halfway_year_and_the_last() {
    let mut plan = simple_plan();
    plan.assumptions.retirement_year = 2041.0;
    let mut projection = evaluate_plan(&plan, AS_OF).projection;
    assert_eq!(projection.rows.last().unwrap().year, 2040);
    for last in [2040, 2033, 2032, 2031, 2030] {
        projection.rows.retain(|r| r.year <= last);
        let (quarter, three_quarters) = quarter_years(&projection).unwrap();
        let half = halfway_year(&projection).unwrap();
        assert!(2026 < quarter && quarter < half && half < three_quarters && three_quarters < last, "{last}");
    }
    projection.rows.retain(|r| r.year <= 2029);
    assert_eq!(quarter_years(&projection), None);
}

#[test]
fn milestones_name_the_first_year_of_each_round_sum() {
    let totals = [120_000.0, 240_000.0, 260_000.0, 240_000.0, 1_000_000.0, 2_400_000.0, 5_100_000.0];
    let expected = vec![(250_000.0, 2), (500_000.0, 4), (1_000_000.0, 4), (2_500_000.0, 6), (5_000_000.0, 6)];
    assert_eq!(wealth_milestones(&totals), expected);
    assert_eq!(wealth_milestones(&[80_000.0, 90_000.0]), vec![]);
    assert_eq!(wealth_milestones(&[]), vec![]);
}

#[test]
fn a_contribution_already_paid_in_this_month_is_not_added_again() {
    let mut plan = simple_plan();
    let estimate = |plan: &FinancialPlan, month, day| {
        project_wealth(plan, CalendarDate::new(2026, month, day)).rows[0].balances["a"]
    };
    assert_eq!(estimate(&plan, 12, 31), 1100.0);
    plan.assets[0].contribution_day = Some(25.0);
    assert_eq!(estimate(&plan, 12, 24), 1100.0);
    assert_eq!(estimate(&plan, 12, 25), 1000.0);
    // The 31st is the last day in shorter months.
    plan.assets[0].contribution_day = Some(31.0);
    assert_eq!(estimate(&plan, 2, 27), 1000.0 + 11.0 * 100.0);
    assert_eq!(estimate(&plan, 2, 28), 1000.0 + 10.0 * 100.0);
    // Other years are not touched by the day.
    assert_eq!(remaining_contributions(&plan.assets[0], CalendarDate::new(2025, 6, 31), 2026), 12);
    assert_eq!(remaining_contributions(&plan.assets[0], CalendarDate::new(2027, 6, 31), 2026), 0);
}

#[test]
fn the_savings_rate_counts_the_salary_of_the_whole_year() {
    let mut plan = common::test_plan();
    plan.assumptions.monthly_net_salary = 6000.0;
    plan.assumptions.salary_payments_per_year = 13.0;
    let savings = evaluate_plan(&plan, CalendarDate::new(2026, 12, 1)).summary.savings;
    assert_close(savings.rate, savings.annual / 78_000.0, 9);
}
