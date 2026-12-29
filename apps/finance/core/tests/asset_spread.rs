mod common;

use common::{asset, test_plan};
use finanzapp_core::*;

const JANUARY: CalendarDate = CalendarDate { year: 2026, month: 1, day: 1 };

fn spread(risk: Risk) -> AssetSpread {
    let mut plan = test_plan();
    plan.history.clear();
    plan.assets = vec![asset("x", "X", AssetCategory::Free, 20_000.0, 300.0, 0.07)];
    plan.assets[0].risk = Some(risk);
    asset_spreads(&plan, JANUARY).remove(0)
}

#[test]
fn the_base_case_is_the_one_of_the_projection() {
    let plan = test_plan();
    let evaluation = evaluate_plan(&plan, JANUARY);
    let spreads = asset_spreads(&plan, JANUARY);
    // Not the emergency fund.
    assert_eq!(spreads.iter().map(|s| s.name.as_str()).collect::<Vec<_>>(), ["Säule 3a", "ETF", "Krypto"]);
    let prices = 1.02_f64.powi(30);
    for (spread, asset) in spreads.iter().zip(&evaluation.summary.assets) {
        let expected = asset.value_at_retirement / prices;
        assert!((spread.base / expected - 1.0).abs() < 0.001, "{} {expected}", spread.base);
    }
}

#[test]
fn ups_and_downs_spread_the_courses_around_the_same_base_case() {
    let all = [Risk::Mixed, Risk::Stocks, Risk::SingleStocks, Risk::Crypto].map(spread);
    for spread in &all {
        assert_eq!(spread.base, all[0].base);
        // With contributions, too, although those bought in bad years would lift it.
        let middle = spread.range.middle / spread.base;
        assert!((0.98..1.02).contains(&middle), "{spread:?}");
    }
    assert!(all.windows(2).all(|w| w[1].range.low < w[0].range.low && w[1].range.high > w[0].range.high));
}

#[test]
fn nothing_without_ups_and_downs_or_in_retirement() {
    let mut plan = test_plan();
    plan.assumptions.phase = Phase::Retired;
    assert!(asset_spreads(&plan, JANUARY).is_empty());
    let mut plan = test_plan();
    plan.assets.iter_mut().for_each(|a| a.risk = Some(Risk::Account));
    assert!(asset_spreads(&plan, JANUARY).is_empty());
}
