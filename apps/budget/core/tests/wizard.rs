use budget_core::wizard::*;
use budget_core::{evaluate_budget, summarize_budget, validate_budget};

fn answers() -> WizardAnswers {
    WizardAnswers {
        monthly_salary: 6000.0,
        salary_payments_per_year: 13.0,
        extra_salaries: [ExtraSalary::Spread; 2],
        other_income: 0.0,
        fixed: Amounts::from([
            ("housing", 1600.0),
            ("healthInsurance", 350.0),
            ("taxes", 500.0),
            ("groceries", 500.0),
            ("mobility", 90.0),
            ("communication", 60.0),
            ("insurance", 30.0),
        ]),
        model_id: ModelId::Classic,
        savings: Amounts::from([("emergencyFund", 0.0), ("pillar3a", 600.0), ("investing", 700.0)]),
        lifestyle: Amounts::from([
            ("holidays", 400.0),
            ("clothes", 150.0),
            ("gifts", 80.0),
            ("unexpected", 200.0),
            ("leisure", 300.0),
            ("eatingOut", 300.0),
        ]),
    }
}

#[test]
fn split_models_add_up_to_100_percent() {
    for m in SPLIT_MODELS {
        assert!((m.shares.needs + m.shares.wants + m.shares.savings - 1.0).abs() < 1e-9);
    }
}

#[test]
fn recommends_the_high_fixed_costs_model_above_55_percent() {
    assert_eq!(recommend_model(0.5), ModelId::Classic);
    assert_eq!(recommend_model(0.6), ModelId::HighFixed);
}

#[test]
fn spreads_a_13th_salary_over_12_months() {
    let a = answers();
    assert_eq!(monthly_income(a.monthly_salary, a.salary_payments_per_year, a.extra_salaries, a.other_income), 6500.0);
    assert!(budget_from_wizard(&a).reserved.is_empty());
}

#[test]
fn asks_for_each_extra_salary_on_its_own() {
    use ExtraSalary::*;
    let income = |payments: f64, extra| monthly_income(6000.0, payments, extra, 0.0);
    assert_eq!(income(14.0, [Spread, Spread]), 7000.0);
    assert_eq!(income(14.0, [Taxes, Spread]), 6500.0);
    assert_eq!(income(14.0, [Spread, Other]), 6500.0);
    assert_eq!(income(14.0, [Taxes, Other]), 6000.0);
    assert_eq!(income(13.0, [Taxes, Spread]), 6000.0);
    // Answers for salaries that do not exist change nothing.
    assert_eq!(income(13.0, [Spread, Taxes]), 6500.0);
    assert_eq!(income(12.0, [Taxes, Taxes]), 6000.0);
    assert!(reserved_salaries(6000.0, 12.0, [Taxes, Taxes]).is_empty());
}

#[test]
fn keeps_reserved_salaries_in_the_budget() {
    let extra_salaries = [ExtraSalary::Taxes, ExtraSalary::Other];
    let a = WizardAnswers { salary_payments_per_year: 14.0, extra_salaries, ..answers() };
    let budget = validate_budget(&budget_from_wizard(&a)).unwrap();
    let reserved: Vec<_> = budget.reserved.iter().map(|r| (r.name.as_str(), r.amount, r.purpose.as_str())).collect();
    assert_eq!(reserved, [("13. Monatslohn", 6000.0, "Steuern"), ("14. Monatslohn", 6000.0, "")]);
    assert_eq!(summarize_budget(&budget).income, 6000.0);
    assert_eq!(compare_pots(&a)[0].target, 3000.0);
    // However the extra salaries are used, a year has all 14.
    for extra_salaries in [[ExtraSalary::Spread; 2], [ExtraSalary::Taxes, ExtraSalary::Spread], extra_salaries] {
        let budget = budget_from_wizard(&WizardAnswers { extra_salaries, ..a.clone() });
        assert_eq!(evaluate_budget(&budget).yearly.summary.income, 84000.0);
    }
}

#[test]
fn suggests_savings_matching_the_model_share_emergency_fund_first() {
    let s = suggest_savings(model_by_id(ModelId::Classic), 6500.0, false);
    assert_eq!(total(&s), 1300.0);
    assert_eq!(s["emergencyFund"], 650.0);
    assert!(s["pillar3a"] <= 600.0);
    assert_eq!(suggest_savings(model_by_id(ModelId::Classic), 6500.0, true)["emergencyFund"], 0.0);
}

#[test]
fn splits_the_remaining_amount_completely() {
    assert_eq!(total(&suggest_lifestyle(1234.0)), 1234.0);
    assert_eq!(total(&suggest_lifestyle(-50.0)), 0.0);
}

#[test]
fn suggestions_with_centimes_never_exceed_what_is_left() {
    for available in [1234.65, 387.45, 99.99, 0.55, 2150.5] {
        let suggested = total(&suggest_lifestyle(available));
        assert!((suggested - available).abs() < 1e-6, "{available}: {suggested}");
        assert_eq!(budget_core::math::round_cents(available - suggested), 0.0);
    }
}

#[test]
fn builds_a_valid_budget_with_the_entered_amounts() {
    let a = answers();
    let budget = budget_from_wizard(&a);
    assert!(validate_budget(&budget).is_ok());
    let names: Vec<&str> = budget.categories.iter().map(|c| c.name.as_str()).collect();
    assert_eq!(names, ["Fixkosten", "Sparen & Vorsorge", "Rückstellungen", "Freizeit & Lebensstil"]);
    // Zero amounts are left out.
    let savings: Vec<&str> = budget.categories[1].items.iter().map(|i| i.name.as_str()).collect();
    assert_eq!(savings, ["Säule 3a", "Anlegen"]);
    // Same ids as the TypeScript app.
    assert_eq!(budget.categories[0].items[0].id, "fixed-housing");
    let summary = summarize_budget(&budget);
    assert_eq!(summary.income, 6500.0);
    assert_eq!(summary.expenses, total(&a.fixed) + total(&a.savings) + total(&a.lifestyle));
}

#[test]
fn compares_the_pots_with_the_model() {
    let pots = compare_pots(&answers());
    assert_eq!(pots[0].actual, 3130.0);
    assert_eq!(pots[0].target, 3250.0);
    assert_eq!(pots[1].target_share, 0.3);
    assert!((pots[2].actual_share - 0.2).abs() < 1e-9);
}
