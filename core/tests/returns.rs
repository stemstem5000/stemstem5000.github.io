mod common;

use common::{assert_close, snapshot, test_plan};
use finanzapp_core::*;

fn with_history(history: Vec<YearEndSnapshot>) -> FinancialPlan {
    FinancialPlan { history, ..test_plan() }
}

fn asset_performance<'a>(performance: &'a Performance, id: &str) -> &'a AssetPerformance {
    performance.assets.iter().find(|a| a.asset_id == id).unwrap()
}

#[test]
fn computes_the_modified_dietz_return_per_asset_and_year() {
    // fixture: 3a 6'000 → 14'000 with 7'000 paid in: (14000 − 6000 − 7000) / (6000 + 3500)
    let performance = compute_performance(&test_plan());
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
    let total = compute_performance(&test_plan()).total;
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
    let performance = compute_performance(&plan);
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
    assert_eq!(compute_performance(&plan).evaluated_years, vec![2024]);
}

#[test]
fn has_no_rate_without_invested_capital() {
    let plan = with_history(vec![snapshot(2024, &[], &[]), snapshot(2025, &[], &[])]);
    let performance = compute_performance(&plan);
    let etf = asset_performance(&performance, "etf");
    assert_eq!(etf.summary.years[0].rate, None);
    assert_eq!(etf.summary.average_rate, None);
}

#[test]
fn evaluates_nothing_with_fewer_than_two_recorded_years() {
    let plan = with_history(vec![test_plan().history[1].clone()]);
    let performance = compute_performance(&plan);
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
