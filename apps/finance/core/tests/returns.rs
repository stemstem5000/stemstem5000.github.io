mod common;

use common::{assert_close, snapshot, test_plan};
use finanzapp_core::*;

fn with_history(history: Vec<YearEndSnapshot>) -> FinancialPlan {
    FinancialPlan { history, ..test_plan() }
}

/// Without the current year: 2026 has not begun.
fn finished_years(plan: &FinancialPlan) -> Performance {
    compute_performance(plan, CalendarDate::new(2025, 12))
}

fn asset_performance<'a>(performance: &'a Performance, id: &str) -> &'a AssetPerformance {
    performance.assets.iter().find(|a| a.asset_id == id).unwrap()
}

#[test]
fn computes_the_modified_dietz_return_per_asset_and_year() {
    // fixture: 3a 6'000 → 14'000 with 7'000 paid in: (14000 − 6000 − 7000) / (6000 + 3500)
    let performance = finished_years(&test_plan());
    assert_eq!(performance.evaluated_years, vec![2025]);
    let pillar = asset_performance(&performance, "3a");
    assert_eq!(
        pillar.summary.years,
        vec![YearResult {
            year: 2025,
            start: 6000.0,
            end: 14000.0,
            contributions: 7000.0,
            gain: 1000.0,
            rate: Some(1000.0 / 9500.0)
        }]
    );
    assert_eq!(pillar.expected_return, 0.05);
}

#[test]
fn adds_up_all_assets_for_the_total() {
    let total = finished_years(&test_plan()).total;
    // start 9'500, end 24'500, contributions 13'700 → gain 1'300
    let year = &total.years[0];
    assert_eq!((year.start, year.end, year.contributions, year.gain), (9500.0, 24500.0, 13700.0, 1300.0));
    assert_close(year.rate.unwrap(), 1300.0 / (9500.0 + 6850.0), 12);
    assert_eq!(total.total_gain, 1300.0);
}

#[test]
fn handles_withdrawals_and_losses() {
    let plan = with_history(vec![
        snapshot(2024, &[("etf", 10000.0)], &[]),
        snapshot(2025, &[("etf", 8000.0)], &[("etf", -1000.0)]),
    ]);
    let performance = finished_years(&plan);
    let year = &asset_performance(&performance, "etf").summary.years[0];
    assert_eq!(year.gain, -1000.0);
    assert_eq!(year.rate, Some(-1000.0 / 9500.0));
}

#[test]
fn skips_years_whose_previous_year_is_not_recorded() {
    let plan = with_history(vec![
        snapshot(2021, &[("etf", 1.0)], &[]),
        snapshot(2023, &[("etf", 2.0)], &[]),
        snapshot(2024, &[("etf", 3.0)], &[]),
    ]);
    assert_eq!(finished_years(&plan).evaluated_years, vec![2024]);
}

#[test]
fn has_no_rate_without_invested_capital() {
    let plan = with_history(vec![snapshot(2024, &[], &[]), snapshot(2025, &[], &[])]);
    let performance = finished_years(&plan);
    let etf = asset_performance(&performance, "etf");
    assert_eq!(etf.summary.years[0].rate, None);
    assert_eq!(etf.summary.average_rate, None);
}

#[test]
fn evaluates_nothing_with_fewer_than_two_recorded_years() {
    let plan = with_history(vec![test_plan().history[1].clone()]);
    let performance = finished_years(&plan);
    assert!(performance.evaluated_years.is_empty());
    assert_eq!(
        performance.total,
        PerformanceSummary { years: vec![], total_contributions: 0.0, total_gain: 0.0, average_rate: None }
    );
}

#[test]
fn average_rate_links_yearly_rates_geometrically() {
    assert_close(average_rate(&[Some(0.1), Some(-0.1)]).unwrap(), (1.1f64 * 0.9).sqrt() - 1.0, 12);
    assert_close(average_rate(&[Some(0.05), None, Some(0.05)]).unwrap(), 0.05, 12);
    assert_eq!(average_rate(&[]), None);
}

#[test]
fn the_running_year_counts_up_to_today_but_not_for_the_average() {
    // July: six months of savings are paid in. 3a 14'000 → 20'000 with 6 × 580.
    let plan = test_plan();
    let performance = compute_performance(&plan, CalendarDate::new(2026, 7));
    assert_eq!((performance.evaluated_years.as_slice(), performance.running_year), (&[2025, 2026][..], Some(2026)));
    let pillar = &asset_performance(&performance, "3a").summary;
    assert_close(pillar.years[1].gain, 20_000.0 - 14_000.0 - 3_480.0, 6);
    assert_close(pillar.total_gain, 1_000.0 + 2_520.0, 6);
    assert_eq!(pillar.average_rate.map(|r| (r * 1e9).round()), Some((1000.0f64 / 9500.0 * 1e9).round()));
}

#[test]
fn balances_that_are_not_updated_are_no_loss() {
    let mut plan = test_plan();
    let july = CalendarDate::new(2026, 7);
    for asset in &mut plan.assets {
        asset.balance = plan.history[1].balances.get(&asset.id).copied().unwrap_or(0.0);
    }
    assert_eq!(compute_performance(&plan, july).running_year, None);
    // One is updated: the others stay without gain or loss.
    plan.assets[1].balance = 13_000.0;
    let performance = compute_performance(&plan, july);
    assert_eq!(asset_performance(&performance, "3a").summary.years[1].gain, 0.0);
    assert_close(performance.total.years[1].gain, 13_000.0 - 9_000.0 - 3_000.0, 6);
}

#[test]
fn a_closed_or_unconnected_year_is_not_running() {
    let july = CalendarDate::new(2026, 7);
    let mut plan = test_plan();
    plan.history.push(snapshot(2026, &[("etf", 9_000.0)], &[]));
    assert_eq!(compute_performance(&plan, july).running_year, None);
    let plan = with_history(vec![snapshot(2024, &[("etf", 1.0)], &[])]);
    assert_eq!(compute_performance(&plan, july).running_year, None);
}
