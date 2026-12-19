//! Core data model: everything the user enters. All other numbers are derived
//! from a [`FinancialPlan`] and are never stored (single source of truth).
//!
//! Numbers the user types in a form are `f64`, like in the JSON file: while
//! typing, a field may hold a fraction or NaN, and validation rejects it.

use indexmap::IndexMap;
use serde::{Deserialize, Serialize};

/// Amounts in CHF per asset id, in a stable order.
pub type Amounts = IndexMap<String, f64>;

/// `Pillar3a` = gebundene Vorsorge (Säule 3a), `Free` = frei verfügbar investiert (Säule 3b),
/// `Cash` = Liquidität wie der Notgroschen (zählt nicht zum investierten Vermögen).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum AssetCategory {
    Pillar3a,
    Free,
    Cash,
}

impl AssetCategory {
    pub const ALL: [AssetCategory; 3] = [AssetCategory::Pillar3a, AssetCategory::Free, AssetCategory::Cash];

    /// The value used in the file, e.g. `pillar3a`.
    pub fn key(self) -> &'static str {
        match self {
            AssetCategory::Pillar3a => "pillar3a",
            AssetCategory::Free => "free",
            AssetCategory::Cash => "cash",
        }
    }

    pub fn from_key(key: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|c| c.key() == key)
    }

    pub fn label(self) -> &'static str {
        match self {
            AssetCategory::Pillar3a => "Säule 3a",
            AssetCategory::Free => "Frei (3b)",
            AssetCategory::Cash => "Liquidität",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Asset {
    pub id: String,
    pub name: String,
    pub category: AssetCategory,
    /// Current balance in CHF.
    pub balance: f64,
    /// Planned contribution in CHF per month.
    pub monthly_contribution: f64,
    /// Expected annual return as a fraction, e.g. 0.07 for 7 %.
    pub expected_return: f64,
    /// Optional current unit price (e.g. BTC price) to project its development.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub unit_price: Option<f64>,
}

/// Actual figures of a past year, keyed by asset id.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct YearEndSnapshot {
    pub year: i32,
    /// Balance at the end of the year.
    pub balances: Amounts,
    /// Net amount paid in during the year (negative = withdrawn).
    /// Missing in files written before contributions existed.
    #[serde(default)]
    pub contributions: Amounts,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Assumptions {
    pub current_year: f64,
    /// First year in retirement; the projection runs until the year before.
    pub retirement_year: f64,
    pub monthly_net_salary: f64,
    /// Number of salary payments per year (13 with a 13th month salary).
    pub salary_payments_per_year: f64,
    /// Safe withdrawal rate in retirement, e.g. 0.04.
    pub withdrawal_rate: f64,
    /// Expected annual inflation, e.g. 0.02.
    pub inflation: f64,
    /// AHV + Pensionskasse as share of the monthly net salary, e.g. 0.6.
    pub state_pension_replacement_rate: f64,
    /// Required retirement income as share of the monthly net salary, e.g. 0.8.
    pub target_replacement_rate: f64,
}

impl Assumptions {
    /// Years as integers; only meaningful for a validated plan.
    pub fn current_year(&self) -> i32 {
        self.current_year as i32
    }

    pub fn retirement_year(&self) -> i32 {
        self.retirement_year as i32
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FinancialPlan {
    pub assumptions: Assumptions,
    pub assets: Vec<Asset>,
    pub history: Vec<YearEndSnapshot>,
}

/// One field of [`Assumptions`], so forms and edits can address it generically.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AssumptionField {
    CurrentYear,
    RetirementYear,
    MonthlyNetSalary,
    SalaryPaymentsPerYear,
    WithdrawalRate,
    Inflation,
    StatePensionReplacementRate,
    TargetReplacementRate,
}

impl AssumptionField {
    pub const ALL: [AssumptionField; 8] = [
        Self::CurrentYear,
        Self::RetirementYear,
        Self::MonthlyNetSalary,
        Self::SalaryPaymentsPerYear,
        Self::WithdrawalRate,
        Self::Inflation,
        Self::StatePensionReplacementRate,
        Self::TargetReplacementRate,
    ];

    /// The label of the input, also used in messages.
    pub fn label(self) -> &'static str {
        match self {
            Self::CurrentYear => "Aktuelles Jahr",
            Self::RetirementYear => "Pensionierungsjahr",
            Self::MonthlyNetSalary => "Lohn netto / Monat",
            Self::SalaryPaymentsPerYear => "Monatslöhne pro Jahr",
            Self::WithdrawalRate => "Entnahmerate",
            Self::Inflation => "Inflation",
            Self::StatePensionReplacementRate => "AHV + PK (vom Lohn)",
            Self::TargetReplacementRate => "Nötige Rente (vom Lohn)",
        }
    }

    /// The key in the file, also used in validation paths.
    pub fn key(self) -> &'static str {
        match self {
            Self::CurrentYear => "currentYear",
            Self::RetirementYear => "retirementYear",
            Self::MonthlyNetSalary => "monthlyNetSalary",
            Self::SalaryPaymentsPerYear => "salaryPaymentsPerYear",
            Self::WithdrawalRate => "withdrawalRate",
            Self::Inflation => "inflation",
            Self::StatePensionReplacementRate => "statePensionReplacementRate",
            Self::TargetReplacementRate => "targetReplacementRate",
        }
    }

    pub fn get(self, a: &Assumptions) -> f64 {
        match self {
            Self::CurrentYear => a.current_year,
            Self::RetirementYear => a.retirement_year,
            Self::MonthlyNetSalary => a.monthly_net_salary,
            Self::SalaryPaymentsPerYear => a.salary_payments_per_year,
            Self::WithdrawalRate => a.withdrawal_rate,
            Self::Inflation => a.inflation,
            Self::StatePensionReplacementRate => a.state_pension_replacement_rate,
            Self::TargetReplacementRate => a.target_replacement_rate,
        }
    }

    pub fn set(self, a: &mut Assumptions, value: f64) {
        let field = match self {
            Self::CurrentYear => &mut a.current_year,
            Self::RetirementYear => &mut a.retirement_year,
            Self::MonthlyNetSalary => &mut a.monthly_net_salary,
            Self::SalaryPaymentsPerYear => &mut a.salary_payments_per_year,
            Self::WithdrawalRate => &mut a.withdrawal_rate,
            Self::Inflation => &mut a.inflation,
            Self::StatePensionReplacementRate => &mut a.state_pension_replacement_rate,
            Self::TargetReplacementRate => &mut a.target_replacement_rate,
        };
        *field = value;
    }
}

/// A calendar month, used as "today" for the calculation.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CalendarDate {
    pub year: i32,
    /// 1 = January … 12 = December.
    pub month: u32,
}

impl CalendarDate {
    pub fn new(year: i32, month: u32) -> Self {
        Self { year, month }
    }
}
