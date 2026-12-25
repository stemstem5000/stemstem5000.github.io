mod common;

use common::{amounts, test_plan};
use finanzapp_core::*;

#[test]
fn add_asset_creates_a_unique_id_and_keeps_the_plan_valid() {
    let mut plan = test_plan();
    add_asset(&mut plan);
    add_asset(&mut plan);
    let mut ids: Vec<_> = plan.assets.iter().map(|a| a.id.clone()).collect();
    let count = ids.len();
    ids.sort();
    ids.dedup();
    assert_eq!(ids.len(), count);
    assert!(validate_plan(&plan).is_ok());
}

#[test]
fn remove_asset_also_removes_it_from_all_snapshots() {
    let mut plan = test_plan();
    remove_asset(&mut plan, "krypto");
    let ids: Vec<_> = plan.assets.iter().map(|a| a.id.as_str()).collect();
    assert_eq!(ids, vec!["3a", "etf", "notgroschen"]);
    assert_eq!(plan.history[1].balances, amounts(&[("3a", 14000.0), ("etf", 9000.0)]));
    assert_eq!(plan.history[1].contributions, amounts(&[("3a", 7000.0), ("etf", 5500.0)]));
    assert!(validate_plan(&plan).is_ok());
}

#[test]
fn asset_mut_changes_only_the_targeted_asset() {
    let mut plan = test_plan();
    asset_mut(&mut plan, "etf").unwrap().balance = 1000.0;
    assert_eq!(plan.assets[1].balance, 1000.0);
    assert_eq!(plan.assets[0], test_plan().assets[0]);
}

#[test]
fn add_past_year_adds_the_year_before_the_oldest_snapshot_with_zero_values() {
    let mut plan = test_plan();
    add_past_year(&mut plan);
    let years: Vec<_> = plan.history.iter().map(|s| s.year).collect();
    assert_eq!(years, vec![2023, 2024, 2025]);
    let zeros = amounts(&[("3a", 0.0), ("etf", 0.0), ("krypto", 0.0), ("notgroschen", 0.0)]);
    assert_eq!(plan.history[0], YearEndSnapshot { year: 2023, balances: zeros.clone(), contributions: zeros });
    assert!(validate_plan(&plan).is_ok());

    add_past_year(&mut plan);
    let years: Vec<_> = plan.history.iter().map(|s| s.year).collect();
    assert_eq!(years, vec![2022, 2023, 2024, 2025]);
}

#[test]
fn add_past_year_starts_with_the_previous_year_when_there_is_no_history() {
    let mut plan = FinancialPlan { history: vec![], ..test_plan() };
    add_past_year(&mut plan);
    assert_eq!(plan.history[0].year, 2025);
}

#[test]
fn close_year_records_balances_and_planned_contributions_and_advances_the_year() {
    let mut plan = test_plan();
    close_year(&mut plan);
    assert_eq!(plan.assumptions.current_year, 2027.0);
    let years: Vec<_> = plan.history.iter().map(|s| s.year).collect();
    assert_eq!(years, vec![2024, 2025, 2026]);
    assert_eq!(
        plan.history[2].balances,
        amounts(&[("3a", 20000.0), ("etf", 15000.0), ("krypto", 3000.0), ("notgroschen", 15000.0)])
    );
    assert_eq!(
        plan.history[2].contributions,
        amounts(&[("3a", 6960.0), ("etf", 6000.0), ("krypto", 1200.0), ("notgroschen", 0.0)])
    );
    assert!(validate_plan(&plan).is_ok());
}

#[test]
fn year_end_proposal_uses_current_balances_and_planned_savings() {
    let plan = test_plan();
    let proposal = year_end_proposal(&plan);
    assert_eq!(proposal.year, 2026);
    assert_eq!(proposal.balances["etf"], 15000.0);
    assert_eq!(proposal.contributions["etf"], 6000.0);
}

#[test]
fn year_end_proposal_prefers_values_already_recorded_for_the_year() {
    let mut plan = test_plan();
    plan.assumptions.current_year = 2025.0;
    plan.history.retain(|s| s.year < 2025);
    plan.history.push(YearEndSnapshot {
        year: 2025,
        balances: amounts(&[("etf", 9000.0)]),
        contributions: amounts(&[("etf", 5500.0)]),
    });
    let proposal = year_end_proposal(&plan);
    assert_eq!(proposal.balances["etf"], 9000.0);
    assert_eq!(proposal.contributions["etf"], 5500.0);
    // Assets without a recorded value fall back to the plan.
    assert_eq!(proposal.balances["3a"], 20000.0);
}

#[test]
fn close_year_with_records_the_entered_values_and_takes_them_as_new_balances() {
    let mut plan = test_plan();
    let mut actual = year_end_proposal(&plan);
    actual.balances.insert("etf".to_owned(), 16_500.0);
    actual.contributions.insert("etf".to_owned(), 5_000.0);
    close_year_with(&mut plan, &actual);

    assert_eq!(plan.assumptions.current_year, 2027.0);
    let closed = plan.history.iter().find(|s| s.year == 2026).unwrap();
    assert_eq!(closed.balances["etf"], 16_500.0);
    assert_eq!(closed.contributions["etf"], 5_000.0);
    assert_eq!(asset_mut(&mut plan, "etf").unwrap().balance, 16_500.0);
    assert!(validate_plan(&plan).is_ok());
}

#[test]
fn year_is_over_once_the_calendar_year_has_passed() {
    let plan = test_plan();
    assert!(!year_is_over(&plan, CalendarDate::new(2026, 12, 1)));
    assert!(year_is_over(&plan, CalendarDate::new(2027, 1, 1)));
}

#[test]
fn a_year_can_be_closed_from_its_last_day_on() {
    let mut plan = test_plan();
    let last_day = CalendarDate::new(2026, 12, 31);
    assert_eq!(year_to_close(&plan, CalendarDate::new(2026, 12, 30)), None);
    assert_eq!(year_to_close(&plan, last_day), Some(2026));
    assert_eq!(year_to_close(&create_empty_plan(2026), last_day), None);
    assert_eq!(year_to_close(&plan, CalendarDate::new(2027, 1, 1)), Some(2026));
    assert_eq!(year_to_close(&plan, CalendarDate::new(2028, 2, 1)), Some(2026));
    // Closed on the last day, the plan is a day ahead of the calendar: nothing is wrong with that.
    close_year(&mut plan);
    assert_eq!(year_to_close(&plan, last_day), None);
    let year_fits = |today| {
        let checks = evaluate_plan(&plan, today).checks;
        checks.iter().find(|c| c.id == "current-year-matches-date").unwrap().passed
    };
    assert!(year_fits(last_day));
    assert!(year_fits(CalendarDate::new(2027, 1, 1)));
    assert!(!year_fits(CalendarDate::new(2026, 12, 30)));
}

#[test]
fn reports_pillar3a_payments_above_the_yearly_maximum() {
    let mut plan = create_empty_plan(2026);
    assert_eq!(plan.pillar3a_max_yearly(), 7258.0);
    plan.assets.push(common::asset("3a", "3a Konto", AssetCategory::Pillar3a, 0.0, 500.0, 0.01));
    plan.assets.push(common::asset("etf", "ETF", AssetCategory::Free, 0.0, 1000.0, 0.05));
    assert_eq!(plan.pillar3a_excess(), None); // 6'000 ≤ 7'258
    plan.assets.push(common::asset("3a-2", "3a Depot", AssetCategory::Pillar3a, 0.0, 200.0, 0.04));
    assert_eq!(plan.pillar3a_excess(), Some(8400.0 - 7258.0));
    plan.assumptions.current_year = 2027.0;
    assert_eq!(plan.pillar3a_excess(), Some(8400.0 - 7373.0));
    // Self-employed without a Pensionskasse: 20 % of the income.
    plan.assumptions.without_pension_fund = true;
    assert_eq!(plan.pillar3a_excess(), None);
    plan.assumptions.monthly_net_salary = 3_000.0;
    common::assert_close(plan.pillar3a_excess().unwrap(), 8400.0 - 7200.0, 6);
}

#[test]
fn an_assumed_retirement_year_follows_the_birth_year() {
    let mut a = create_empty_plan(2026).assumptions;
    assert_eq!((a.retirement_year, a.retirement_year_assumed), (2056.0, true));
    set_birth_year(&mut a, Some(1986.0));
    assert_eq!(a.retirement_year, 2051.0);
    // While typing nothing jumps around.
    set_birth_year(&mut a, Some(198.0));
    assert_eq!(a.retirement_year, 2051.0);
    set_birth_year(&mut a, Some(1987.0));
    assert_eq!(a.retirement_year, 2052.0);
    // A chosen year stays, until it is cleared.
    set_retirement_year(&mut a, Some(2048.0));
    set_birth_year(&mut a, Some(1980.0));
    assert_eq!((a.retirement_year, a.retirement_year_assumed), (2048.0, false));
    set_retirement_year(&mut a, None);
    assert_eq!((a.retirement_year, a.retirement_year_assumed), (2045.0, true));
}

#[test]
fn a_plan_from_before_keeps_its_retirement_year() {
    let mut a = test_plan().assumptions; // no birth year, 2056
    set_birth_year(&mut a, Some(1986.0));
    assert_eq!(a.retirement_year, 2056.0);
}
