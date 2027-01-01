#![allow(dead_code)]

use finanzapp_core::{Amounts, Asset, AssetCategory, Assumptions, FinancialPlan, Phase, YearEndSnapshot};

pub fn amounts(pairs: &[(&str, f64)]) -> Amounts {
    pairs.iter().map(|(id, value)| ((*id).to_owned(), *value)).collect()
}

pub fn asset(id: &str, name: &str, category: AssetCategory, balance: f64, monthly: f64, expected: f64) -> Asset {
    Asset {
        id: id.to_owned(),
        name: name.to_owned(),
        category,
        balance,
        monthly_contribution: monthly,
        contribution_day: None,
        expected_return: expected,
        costs: None,
        unit_price: None,
        units: None,
        risk: None,
    }
}

pub fn snapshot(year: i32, balances: &[(&str, f64)], contributions: &[(&str, f64)]) -> YearEndSnapshot {
    YearEndSnapshot { year, balances: amounts(balances), contributions: amounts(contributions) }
}

/// Fixed, fictional plan for deterministic tests.
pub fn test_plan() -> FinancialPlan {
    let mut krypto = asset("krypto", "Krypto", AssetCategory::Free, 3_000.0, 100.0, 0.1);
    krypto.unit_price = Some(80_000.0);
    FinancialPlan {
        assumptions: Assumptions {
            current_year: 2026.0,
            retirement_year: 2056.0,
            retirement_year_assumed: false,
            monthly_net_salary: 6_000.0,
            salary_payments_per_year: 13.0,
            withdrawal_rate: 0.04,
            inflation: 0.02,
            ahv_monthly: None,
            pension_fund_monthly: None,
            without_pension_fund: false,
            full_career: false,
            contributions_grow_with_inflation: false,
            emergency_fund_grows_with_inflation: false,
            target_replacement_rate: 0.8,
            phase: Phase::Working,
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
            asset("3a", "Säule 3a", AssetCategory::Pillar3a, 20_000.0, 580.0, 0.05),
            asset("etf", "ETF", AssetCategory::Free, 15_000.0, 500.0, 0.06),
            krypto,
            asset("notgroschen", "Notgroschen", AssetCategory::Cash, 15_000.0, 0.0, 0.0),
        ],
        history: vec![
            snapshot(
                2024,
                &[("3a", 6_000.0), ("etf", 3_000.0), ("krypto", 500.0)],
                &[("3a", 6_000.0), ("etf", 3_000.0), ("krypto", 500.0)],
            ),
            snapshot(
                2025,
                &[("3a", 14_000.0), ("etf", 9_000.0), ("krypto", 1_500.0)],
                &[("3a", 7_000.0), ("etf", 5_500.0), ("krypto", 1_200.0)],
            ),
        ],
    }
}

pub fn assert_close(actual: f64, expected: f64, digits: i32) {
    let tolerance = 10f64.powi(-digits) / 2.0;
    assert!((actual - expected).abs() < tolerance, "{actual} is not close to {expected}");
}
