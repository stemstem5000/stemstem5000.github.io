//! Answers of the guided setup for a new client, turned into a plan.
//! The current year comes from the clock; the retirement year from birth year and age.

use crate::plan::{Asset, AssetCategory, Assumptions, FinancialPlan, Phase};
use crate::plan_edits::create_empty_plan;

#[derive(Clone, Debug, PartialEq)]
pub struct SavingsAnswer {
    pub balance: f64,
    pub monthly_contribution: f64,
    /// Expected annual return (or interest) as a fraction.
    pub expected_return: f64,
}

#[derive(Clone, Debug, PartialEq)]
pub struct InvestmentAnswer {
    pub name: String,
    pub savings: SavingsAnswer,
}

#[derive(Clone, Debug, PartialEq)]
pub struct WizardAnswers {
    pub birth_year: i32,
    pub retirement_age: i32,
    pub monthly_net_salary: f64,
    pub salary_payments_per_year: f64,
    pub emergency_fund: SavingsAnswer,
    /// None if there is no pillar 3a.
    pub pillar3a: Option<SavingsAnswer>,
    pub investments: Vec<InvestmentAnswer>,
    pub withdrawal_rate: f64,
    pub inflation: f64,
    /// None: estimated from the salary.
    pub ahv_monthly: Option<f64>,
    pub pension_fund_monthly: Option<f64>,
    /// Lowers the estimates; see [`Assumptions::career_gaps`].
    pub career_gaps: bool,
    /// Self-employed without a Pensionskasse; see [`Assumptions::without_pension_fund`].
    pub without_pension_fund: bool,
    pub target_replacement_rate: f64,
}

/// Answers of someone who is retired already.
#[derive(Clone, Debug, PartialEq)]
pub struct RetiredAnswers {
    pub birth_year: i32,
    pub monthly_need: f64,
    pub ahv_monthly: f64,
    pub pension_fund_monthly: f64,
    pub emergency_fund: SavingsAnswer,
    /// None if there is no pillar 3a (any more).
    pub pillar3a: Option<SavingsAnswer>,
    pub investments: Vec<InvestmentAnswer>,
    pub inflation: f64,
    pub plan_until_age: i32,
}

pub const DEFAULT_RETIREMENT_AGE: i32 = 65;

pub fn retirement_year_of(birth_year: i32, retirement_age: i32) -> i32 {
    birth_year + retirement_age
}

fn has_money(savings: &SavingsAnswer) -> bool {
    savings.balance > 0.0 || savings.monthly_contribution > 0.0
}

fn asset(id: String, name: &str, category: AssetCategory, savings: &SavingsAnswer) -> Asset {
    Asset {
        id,
        name: name.trim().to_owned(),
        category,
        balance: savings.balance,
        monthly_contribution: savings.monthly_contribution,
        expected_return: savings.expected_return,
        unit_price: None,
        risk: None,
    }
}

fn assets_from(
    pillar3a: Option<&SavingsAnswer>,
    investments: &[InvestmentAnswer],
    emergency_fund: &SavingsAnswer,
) -> Vec<Asset> {
    let mut assets = Vec::new();
    if let Some(pillar3a) = pillar3a {
        assets.push(asset("3a".to_owned(), "Säule 3a", AssetCategory::Pillar3a, pillar3a));
    }
    for (index, investment) in investments.iter().enumerate() {
        assets.push(asset(format!("anlage-{}", index + 1), &investment.name, AssetCategory::Free, &investment.savings));
    }
    if has_money(emergency_fund) {
        assets.push(asset("notgroschen".to_owned(), "Notgroschen", AssetCategory::Cash, emergency_fund));
    }
    assets
}

/// The plan of someone who is retired. What only matters in working life gets common values.
pub fn retired_plan_from_wizard(answers: &RetiredAnswers, current_year: i32) -> FinancialPlan {
    let empty = create_empty_plan(current_year);
    FinancialPlan {
        assumptions: Assumptions {
            retirement_year: f64::from(retirement_year_of(answers.birth_year, DEFAULT_RETIREMENT_AGE)),
            inflation: answers.inflation,
            ahv_monthly: Some(answers.ahv_monthly),
            pension_fund_monthly: Some(answers.pension_fund_monthly),
            phase: Phase::Retired,
            birth_year: Some(f64::from(answers.birth_year)),
            monthly_need: Some(answers.monthly_need),
            plan_until_age: Some(f64::from(answers.plan_until_age)),
            ..empty.assumptions
        },
        assets: assets_from(answers.pillar3a.as_ref(), &answers.investments, &answers.emergency_fund),
        history: Vec::new(),
    }
}

pub fn plan_from_wizard(answers: &WizardAnswers, current_year: i32) -> FinancialPlan {
    let assets = assets_from(answers.pillar3a.as_ref(), &answers.investments, &answers.emergency_fund);

    FinancialPlan {
        assumptions: Assumptions {
            current_year: f64::from(current_year),
            retirement_year: f64::from(retirement_year_of(answers.birth_year, answers.retirement_age)),
            retirement_year_assumed: answers.retirement_age == DEFAULT_RETIREMENT_AGE,
            monthly_net_salary: answers.monthly_net_salary,
            salary_payments_per_year: answers.salary_payments_per_year,
            withdrawal_rate: answers.withdrawal_rate,
            inflation: answers.inflation,
            ahv_monthly: answers.ahv_monthly,
            pension_fund_monthly: answers.pension_fund_monthly,
            career_gaps: answers.career_gaps,
            without_pension_fund: answers.without_pension_fund,
            cash_counts_for_retirement: false,
            contributions_grow_with_inflation: false,
            target_replacement_rate: answers.target_replacement_rate,
            phase: Phase::Working,
            birth_year: Some(f64::from(answers.birth_year)),
            monthly_need: None,
            plan_until_age: None,
        },
        assets,
        history: Vec::new(),
    }
}
