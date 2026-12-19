//! Answers of the guided setup for a new client, turned into a plan.
//! The current year comes from the clock; the retirement year from birth year and age.

use crate::plan::{Asset, AssetCategory, Assumptions, FinancialPlan};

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
    pub target_replacement_rate: f64,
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
    }
}

pub fn plan_from_wizard(answers: &WizardAnswers, current_year: i32) -> FinancialPlan {
    let mut assets = Vec::new();
    if let Some(pillar3a) = &answers.pillar3a {
        assets.push(asset("3a".to_owned(), "Säule 3a", AssetCategory::Pillar3a, pillar3a));
    }
    for (index, investment) in answers.investments.iter().enumerate() {
        assets.push(asset(format!("anlage-{}", index + 1), &investment.name, AssetCategory::Free, &investment.savings));
    }
    if has_money(&answers.emergency_fund) {
        assets.push(asset("notgroschen".to_owned(), "Notgroschen", AssetCategory::Cash, &answers.emergency_fund));
    }

    FinancialPlan {
        assumptions: Assumptions {
            current_year: f64::from(current_year),
            retirement_year: f64::from(retirement_year_of(answers.birth_year, answers.retirement_age)),
            monthly_net_salary: answers.monthly_net_salary,
            salary_payments_per_year: answers.salary_payments_per_year,
            withdrawal_rate: answers.withdrawal_rate,
            inflation: answers.inflation,
            ahv_monthly: answers.ahv_monthly,
            pension_fund_monthly: answers.pension_fund_monthly,
            pillar3a_max_yearly: crate::plan::DEFAULT_PILLAR3A_MAX_YEARLY,
            cash_counts_for_retirement: false,
            contributions_grow_with_inflation: false,
            target_replacement_rate: answers.target_replacement_rate,
        },
        assets,
        history: Vec::new(),
    }
}
