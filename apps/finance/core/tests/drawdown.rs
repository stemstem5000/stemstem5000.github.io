mod common;

use common::{assert_close, asset, snapshot, test_plan};
use finanzapp_core::*;

const JANUARY: CalendarDate = CalendarDate { year: 2026, month: 1, day: 1 };

/// Age 70 in 2026; needs 4000, gets 13 × 1200 AHV (1300 on average) and 1700 PK, so 1000 a month from the assets.
fn retired(balance: f64, rate: f64, inflation: f64, until: f64) -> FinancialPlan {
    let mut plan = create_empty_plan(2026);
    let a = &mut plan.assumptions;
    a.phase = Phase::Retired;
    a.retirement_year = 2021.0;
    a.birth_year = Some(1956.0);
    a.monthly_need = Some(4_000.0);
    a.ahv_monthly = Some(1_200.0);
    a.pension_fund_monthly = Some(1_700.0);
    a.plan_until_age = Some(until);
    a.inflation = inflation;
    plan.assets = vec![asset("etf", "ETF", AssetCategory::Free, balance, 0.0, rate)];
    plan
}

fn result(plan: &FinancialPlan) -> Drawdown {
    validate_plan(plan).expect("valid");
    evaluate_plan(plan, JANUARY).drawdown.expect("retired")
}

#[test]
fn money_without_growth_lasts_exactly_as_long_as_it_covers_the_withdrawals() {
    // 2026 to 2030 are five years of 12'000.
    let enough = result(&retired(60_000.0, 0.0, 0.0, 74.0));
    assert_eq!(enough.runs_out, None);
    assert_close(enough.withdrawal_monthly, 1_000.0, 6);
    assert_close(enough.max_monthly, 4_000.0, 1);
    assert_close(enough.rows.last().unwrap().total, 0.0, 2);

    let short = result(&retired(54_000.0, 0.0, 0.0, 74.0));
    assert_eq!((short.runs_out, short.runs_out_age), (Some(2030), Some(74)));
    assert_close(short.max_monthly, 3_900.0, 1);
    assert_eq!(short.trend, Trend::Shrinks);
}

#[test]
fn the_highest_spending_lasts_and_a_little_more_does_not() {
    let mut plan = retired(300_000.0, 0.03, 0.02, 95.0);
    let max = result(&plan).max_monthly;
    plan.assumptions.monthly_need = Some(max);
    assert_eq!(result(&plan).runs_out, None);
    plan.assumptions.monthly_need = Some(max + 5.0);
    assert!(result(&plan).runs_out.is_some());
}

#[test]
fn the_wealth_grows_stays_or_shrinks_with_what_is_taken() {
    let with = |withdrawal: f64| {
        let mut plan = retired(400_000.0, 0.04, 0.01, 95.0);
        plan.assumptions.monthly_need = None;
        plan.assumptions.monthly_withdrawal = Some(withdrawal);
        result(&plan)
    };
    let nothing = with(0.0);
    assert_eq!((nothing.trend, nothing.runs_out, nothing.lasts_until), (Trend::Grows, None, None));
    assert!(nothing.change() > 0.1);
    // Taking exactly what keeps it, the wealth is worth the same at the end.
    let keeping = nothing.keeping_withdrawal.unwrap();
    assert!(keeping > 0.0);
    let kept = with(keeping);
    assert_eq!(kept.trend, Trend::Stays);
    assert_close(kept.available_at_end / kept.available, 1.0, 3);
    let much = with(3_000.0);
    assert_eq!(much.trend, Trend::Shrinks);
    assert_eq!(much.lasts_until, much.runs_out);
    assert!(much.runs_out_age.unwrap() < 95);
}

#[test]
fn money_that_lasts_beyond_the_planned_age_says_until_when() {
    // 2026 to 2035 are ten years of 12'000; the plan only looks at five.
    let drawdown = result(&retired(120_000.0, 0.0, 0.0, 74.0));
    assert_eq!((drawdown.trend, drawdown.runs_out), (Trend::Shrinks, None));
    assert_eq!((drawdown.lasts_until, drawdown.lasts_until_age), (Some(2036), Some(80)));
    assert_eq!(drawdown.keeping_withdrawal, Some(0.0));
}

#[test]
fn the_need_is_the_pensions_and_what_is_taken_from_the_wealth() {
    let mut plan = retired(100_000.0, 0.0, 0.0, 95.0);
    assert_eq!(result(&plan).withdrawal_monthly, 1_000.0); // an older plan with the need
    plan.assumptions.monthly_withdrawal = Some(500.0);
    assert_eq!(result(&plan).need_monthly, 3_500.0);
    // A higher pension is more to live on and leaves the withdrawal alone.
    plan.assumptions.pension_fund_monthly = Some(2_000.0);
    assert_eq!((result(&plan).need_monthly, result(&plan).withdrawal_monthly), (3_800.0, 500.0));
}

#[test]
fn a_withdrawal_that_stays_the_same_takes_the_same_francs_every_year() {
    let mut plan = retired(300_000.0, 0.02, 0.02, 95.0);
    let rising = result(&plan);
    plan.assumptions.withdrawal_stays_same = true;
    let same = result(&plan);
    let taken = |d: &Drawdown, i: usize| d.rows[i].flows.unwrap().withdrawal;
    assert_close(taken(&same, 1), 12_000.0, 4);
    assert_close(taken(&same, 20), 12_000.0, 4);
    assert!(taken(&rising, 1) > 12_000.0);
    // The pensions develop as before, and the money lasts longer.
    assert_eq!(same.rows[5].flows.unwrap().pensions, rising.rows[5].flows.unwrap().pensions);
    assert!(same.available_at_end > rising.available_at_end);
    assert!(same.max_withdrawal() > rising.max_withdrawal());
    // Only in the file once it is on.
    let json = serde_json::to_value(&plan).unwrap();
    assert_eq!(json["assumptions"]["withdrawalStaysSame"], true);
    assert!(serde_json::to_value(test_plan()).unwrap()["assumptions"].get("withdrawalStaysSame").is_none());
}

#[test]
fn living_on_the_pensions_alone_is_no_shortfall() {
    let mut plan = retired(0.0, 0.0, 0.02, 95.0);
    plan.assumptions.monthly_withdrawal = Some(0.0);
    assert!(result(&plan).lives_on_pensions());
    assert!(evaluate_plan(&plan, JANUARY).checks.iter().all(|c| c.passed));
    plan.assumptions.birth_year = Some(1928.0); // 98: older than the usual horizon
    plan.assumptions.plan_until_age = None;
    assert_eq!(result(&plan).until_age, 103);
}

#[test]
fn ahv_keeps_its_purchasing_power_and_the_pension_fund_loses_it() {
    let drawdown = result(&retired(500_000.0, 0.02, 0.02, 95.0));
    let next = drawdown.rows[1].flows.unwrap();
    assert_close(next.need, 48_000.0 * 1.02, 4);
    assert_close(next.pensions, 15_600.0 * 1.02 + 20_400.0, 4);
    // Taken at the start of the year, the rest earns the return.
    let before = drawdown.rows[0].total;
    assert_close(drawdown.rows[1].total, (before - next.withdrawal) * 1.02, 4);
    assert_close(drawdown.rows[1].total_real, before - next.withdrawal, 4);
}

#[test]
fn pensions_beyond_the_need_do_not_add_to_the_wealth() {
    let mut plan = retired(50_000.0, 0.0, 0.0, 80.0);
    plan.assumptions.monthly_need = Some(2_000.0);
    let drawdown = result(&plan);
    assert_eq!(drawdown.withdrawal_monthly, 0.0);
    assert!(drawdown.rows.iter().all(|r| r.total == 50_000.0));
}

#[test]
fn withdrawals_are_taken_in_proportion_and_cash_stays_as_a_reserve() {
    let mut plan = retired(90_000.0, 0.0, 0.0, 74.0);
    plan.assets.push(asset("3a", "3a", AssetCategory::Pillar3a, 30_000.0, 0.0, 0.0));
    plan.assets.push(asset("cash", "Notgroschen", AssetCategory::Cash, 20_000.0, 0.0, 0.0));
    let first = &result(&plan).rows[0];
    assert_close(
        first.balances["etf"],
        90_000.0 * (1.0 - 12_000.0 / (120_000.0 - result(&plan).payout_tax.unwrap().tax)),
        4,
    );
    // Of the pillar 3a only what is left after the tax can be lived on.
    let tax = result(&plan).payout_tax.unwrap();
    assert!(tax.tax > 300.0 && tax.tax < 2_400.0);
    let after_tax = 30_000.0 - tax.tax;
    assert_close(first.balances["3a"], after_tax * (1.0 - 12_000.0 / (90_000.0 + after_tax)), 4);
    assert_close(first.balances["cash"], 20_000.0, 4);

    assert_close(result(&plan).available, 90_000.0 + after_tax, 4);
    assert_close(result(&plan).reserve(140_000.0), 20_000.0, 4);
}

#[test]
fn the_current_year_only_takes_the_months_to_come() {
    let plan = retired(60_000.0, 0.0, 0.0, 95.0);
    let december = evaluate_plan(&plan, CalendarDate::new(2026, 12, 1)).drawdown.unwrap();
    assert_close(december.rows[0].total, 59_000.0, 4);
}

#[test]
fn without_wealth_the_pensions_decide() {
    let mut plan = retired(0.0, 0.0, 0.0, 95.0);
    let drawdown = result(&plan);
    assert_eq!(drawdown.runs_out, Some(2026));
    assert_close(drawdown.max_monthly, 3_000.0, 1);
    plan.assets.clear();
    assert_close(result(&plan).max_monthly, 3_000.0, 1);
}

#[test]
fn retirement_needs_its_own_inputs_but_no_future_retirement_year() {
    let mut plan = retired(1.0, 0.0, 0.0, 95.0);
    assert!(validate_plan(&plan).is_ok());
    plan.assumptions.birth_year = None;
    plan.assumptions.monthly_need = None;
    let paths: Vec<String> = validate_plan(&plan).unwrap_err().into_iter().map(|i| i.path).collect();
    assert_eq!(paths, ["assumptions.birthYear", "assumptions.monthlyWithdrawal"]);

    let too_old = retired(1.0, 0.0, 0.0, 70.0);
    assert_eq!(validate_plan(&too_old).unwrap_err()[0].path, "assumptions.planUntilAge");
}

#[test]
fn switching_proposes_what_the_plan_expected_and_loses_nothing() {
    let before = test_plan();
    let mut plan = before.clone();
    plan.assumptions.pension_fund_monthly = Some(1_250.0);
    retire(&mut plan);
    let a = &plan.assumptions;
    // 6000 × 13 / 12 × 80 % to live on
    assert_close(need_monthly(a).unwrap(), 5_200.0, -1); // up to rounding
    assert_eq!(a.pension_fund_monthly, Some(1_250.0));
    assert!(a.ahv_monthly.is_some());
    assert_eq!((&plan.assets, &plan.history), (&before.assets, &before.history));

    plan.assumptions.birth_year = Some(1960.0);
    let evaluation = evaluate_plan(&validate_plan(&plan).unwrap(), JANUARY);
    let drawdown = evaluation.drawdown.as_ref().unwrap();
    assert_eq!(drawdown.rows[0].year, 2024); // the recorded years stay
    assert!(evaluation.checks.iter().all(|c| c.passed || c.kind == CheckKind::Goal));

    resume_work(&mut plan);
    assert!(evaluate_plan(&validate_plan(&plan).unwrap(), JANUARY).drawdown.is_none());
}

#[test]
fn an_empty_hidden_field_does_not_block_retirement() {
    let mut plan = test_plan();
    plan.assumptions.retirement_year = f64::NAN;
    plan.assumptions.monthly_net_salary = f64::NAN;
    plan.assets[0].monthly_contribution = f64::NAN;
    retire(&mut plan);
    let paths: Vec<String> = validate_plan(&plan).unwrap_err().into_iter().map(|i| i.path).collect();
    assert!(!paths.iter().any(|p| p.contains("retirementYear") || p.contains("Salary") || p.contains("assets")));
}

#[test]
fn the_plan_notices_when_retirement_is_reached() {
    let mut plan = test_plan();
    assert_eq!(retirement_reached(&plan, JANUARY), None);
    assert_eq!(retirement_reached(&plan, CalendarDate::new(2056, 1, 1)), Some(2056));
    plan.assumptions.retirement_year = 2026.0;
    assert_eq!(retirement_reached(&plan, JANUARY), Some(2026));
    plan.assumptions.retirement_year = 205.0; // while typing 2056
    assert_eq!(retirement_reached(&plan, JANUARY), None);
    plan.assumptions.retirement_year = 2026.0;
    retire(&mut plan);
    assert_eq!(retirement_reached(&plan, JANUARY), None);
}

#[test]
fn closing_a_year_proposes_the_planned_withdrawals() {
    let mut plan = retired(100_000.0, 0.0, 0.0, 95.0);
    let proposal = year_end_proposal(&plan);
    assert_eq!(proposal.contributions["etf"], -12_000.0);
    close_year_with(&mut plan, &snapshot(2026, &[("etf", 90_000.0)], &[("etf", -12_000.0)]));
    assert_eq!(plan.assumptions.current_year(), 2027);
    assert!(validate_plan(&plan).is_ok());
}

#[test]
fn files_of_working_people_stay_as_they_were() {
    let json = serde_json::to_value(test_plan()).unwrap();
    for key in ["phase", "birthYear", "monthlyNeed", "monthlyWithdrawal", "planUntilAge"] {
        assert!(json["assumptions"].get(key).is_none(), "{key}");
    }
    let plan = with_emergency_fund(retired(1.0, 0.0, 0.0, 95.0));
    assert_eq!(validate_plan_value(serde_json::to_value(&plan).unwrap()).unwrap(), plan);
}

#[test]
fn the_wizard_makes_a_valid_plan_for_retired_people() {
    let savings = |balance: f64| SavingsAnswer { balance, monthly_contribution: 0.0, expected_return: 0.02 };
    let answers = RetiredAnswers {
        birth_year: 1956,
        monthly_withdrawal: 1_000.0,
        ahv_monthly: 2_000.0,
        ahv_starts_later: false,
        pension_fund_monthly: 1_000.0,
        emergency_fund: savings(20_000.0),
        pillar3a: None,
        investments: vec![InvestmentAnswer { name: "ETF".into(), savings: savings(200_000.0), risk: None }],
        inflation: 0.01,
    };
    let plan = validate_plan(&retired_plan_from_wizard(&answers, 2026)).unwrap();
    assert_eq!(plan.assets.len(), 2);
    assert!(evaluate_plan(&plan, JANUARY).drawdown.is_some());
}

#[test]
fn a_new_plan_is_named_after_its_person() {
    assert_eq!(finanzapp_core::person_name("anna"), "Anna");
    assert_eq!(finanzapp_core::person_name("anna.b2"), "anna.b2");
    assert_eq!(finanzapp_core::person_name(""), "");
}
