use finanzapp_core::*;

fn no_savings() -> SavingsAnswer {
    SavingsAnswer { balance: 0.0, monthly_contribution: 0.0, expected_return: 0.0 }
}

fn answers() -> WizardAnswers {
    WizardAnswers {
        birth_year: 1995,
        retirement_age: DEFAULT_RETIREMENT_AGE,
        monthly_net_salary: 6000.0,
        salary_payments_per_year: 12.0,
        emergency_fund: no_savings(),
        pillar3a: None,
        investments: vec![],
        withdrawal_rate: DEFAULT_WITHDRAWAL_RATE,
        inflation: DEFAULT_INFLATION,
        ahv_monthly: None,
        pension_fund_monthly: Some(1500.0),
        without_pension_fund: false,
        target_replacement_rate: DEFAULT_TARGET_REPLACEMENT_RATE,
    }
}

#[test]
fn derives_the_years_and_takes_over_income_and_assumptions() {
    let plan = plan_from_wizard(&WizardAnswers { salary_payments_per_year: 13.0, ..answers() }, 2026);
    assert_eq!(
        plan.assumptions,
        Assumptions {
            current_year: 2026.0,
            retirement_year: 2060.0,
            retirement_year_assumed: true,
            monthly_net_salary: 6000.0,
            salary_payments_per_year: 13.0,
            withdrawal_rate: 0.04,
            inflation: 0.015,
            ahv_monthly: None,
            pension_fund_monthly: Some(1500.0),
            without_pension_fund: false,
            full_career: false,
            target_replacement_rate: 0.8,
            contributions_grow_with_inflation: false,
            emergency_fund_grows_with_inflation: false,
            phase: finanzapp_core::Phase::Working,
            birth_year: Some(1995.0),
            monthly_withdrawal: None,
            withdrawal_stays_same: false,
            ahv_starts_later: false,
            wealth_tax_from_wealth: false,
            canton: None,
            pillar3a_payout_years: None,
            monthly_need: None,
            plan_until_age: None,
        }
    );
    assert!(plan.history.is_empty());
    assert!(validate_plan(&plan).is_ok());
}

#[test]
fn creates_assets_in_the_order_3a_investments_emergency_fund() {
    let investment = |name: &str, balance, monthly, expected| InvestmentAnswer {
        name: name.to_owned(),
        savings: SavingsAnswer { balance, monthly_contribution: monthly, expected_return: expected },
        risk: None,
    };
    let plan = plan_from_wizard(
        &WizardAnswers {
            pillar3a: Some(SavingsAnswer { balance: 10000.0, monthly_contribution: 588.0, expected_return: 0.04 }),
            investments: vec![investment(" ETF ", 5000.0, 300.0, 0.06), investment("Bitcoin", 1000.0, 100.0, 0.1)],
            emergency_fund: SavingsAnswer { balance: 12000.0, monthly_contribution: 0.0, expected_return: 0.005 },
            ..answers()
        },
        2026,
    );
    let summary: Vec<_> = plan.assets.iter().map(|a| (a.id.as_str(), a.name.as_str(), a.category)).collect();
    assert_eq!(
        summary,
        vec![
            ("3a", "Säule 3a", AssetCategory::Pillar3a),
            ("anlage-1", "ETF", AssetCategory::Free),
            ("anlage-2", "Bitcoin", AssetCategory::Free),
            ("notgroschen", "Notgroschen", AssetCategory::Cash),
        ]
    );
    assert_eq!((plan.assets[3].balance, plan.assets[3].expected_return), (12000.0, 0.005));
    assert!(validate_plan(&plan).is_ok());
}

#[test]
fn leaves_out_a_missing_pillar_3a_but_keeps_an_empty_emergency_fund() {
    let plan = plan_from_wizard(&answers(), 2026);
    assert_eq!(plan.assets.iter().map(|a| a.id.as_str()).collect::<Vec<_>>(), ["notgroschen"]);
}

#[test]
fn produces_a_plan_the_validator_rejects_when_retirement_is_not_in_the_future() {
    assert!(validate_plan(&plan_from_wizard(&WizardAnswers { birth_year: 1950, ..answers() }, 2026)).is_err());
}

#[test]
fn takes_over_being_self_employed_without_a_pension_fund() {
    let answers = WizardAnswers { without_pension_fund: true, ..answers() };
    assert!(plan_from_wizard(&answers, 2026).assumptions.without_pension_fund);
}

#[test]
fn an_investment_from_the_list_brings_its_costs() {
    let named = |name: &str| InvestmentAnswer { name: name.to_owned(), savings: no_savings(), risk: None };
    let fund = &market::FUNDS[0];
    let answers = WizardAnswers { investments: vec![named(fund.name), named("Mein Fonds")], ..answers() };
    let plan = plan_from_wizard(&answers, 2027);
    assert_eq!((plan.assets[0].costs, plan.assets[0].risk), (fund.pick().costs, Some(Risk::Stocks)));
    assert_eq!((plan.assets[1].costs, plan.assets[1].risk), (None, None));
}
