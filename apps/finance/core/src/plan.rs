//! Core data model: everything the user enters. All other numbers are derived
//! from a [`FinancialPlan`] and are never stored (single source of truth).
//!
//! Numbers the user types in a form are `f64`, like in the JSON file: while
//! typing, a field may hold a fraction or NaN, and validation rejects it.

use crate::capital_tax::Canton;
use crate::yearly_limits::limits_of;
use indexmap::IndexMap;
use serde::{Deserialize, Deserializer, Serialize};
use spaces_core::lang::tr;

/// Amounts in CHF per asset id, in a stable order.
pub type Amounts = IndexMap<String, f64>;

/// Reads an amount; `null` becomes NaN. An empty field of a draft kept in the browser is stored
/// as `null`: validation then reports it at its field, and the rest of the draft is not lost.
fn amount<'de, D: Deserializer<'de>>(deserializer: D) -> Result<f64, D::Error> {
    Ok(Option::<f64>::deserialize(deserializer)?.unwrap_or(f64::NAN))
}

/// The same for the amounts of a year.
fn amounts<'de, D: Deserializer<'de>>(deserializer: D) -> Result<Amounts, D::Error> {
    let read = IndexMap::<String, Option<f64>>::deserialize(deserializer)?;
    Ok(read.into_iter().map(|(id, value)| (id, value.unwrap_or(f64::NAN))).collect())
}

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
            AssetCategory::Pillar3a => tr("Säule 3a", "Pillar 3a"),
            AssetCategory::Free => tr("Frei (3b)", "Free (3b)"),
            AssetCategory::Cash => tr("Liquidität", "Cash"),
        }
    }
}

/// How strongly an asset fluctuates; decides what a stock market crash does to it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Risk {
    Account,
    Mixed,
    Stocks,
    SingleStocks,
    Crypto,
    /// Crypto or single stocks, from when they were one choice. Never offered any more;
    /// [`Asset::chosen_risk`] tells by the name which of the two it is.
    Speculative,
}

impl Risk {
    pub const ALL: [Risk; 5] = [Risk::Account, Risk::Mixed, Risk::Stocks, Risk::SingleStocks, Risk::Crypto];

    /// The value used in the file, e.g. `stocks`.
    pub fn key(self) -> &'static str {
        match self {
            Risk::Account => "account",
            Risk::Mixed => "mixed",
            Risk::Stocks => "stocks",
            Risk::SingleStocks => "singleStocks",
            Risk::Crypto => "crypto",
            Risk::Speculative => "speculative",
        }
    }

    pub fn from_key(key: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|r| r.key() == key)
    }

    pub fn label(self) -> &'static str {
        match self {
            Risk::Account => tr("Konto (keine)", "Account (none)"),
            Risk::Mixed => tr("Gemischt (mittel)", "Mixed (medium)"),
            Risk::Stocks => tr("Aktien (hoch)", "Stocks (high)"),
            Risk::SingleStocks | Risk::Speculative => tr("Einzelne Aktien (sehr hoch)", "Single stocks (very high)"),
            Risk::Crypto => tr("Krypto (extrem)", "Crypto (extreme)"),
        }
    }

    /// How far the average return over many years may be off the expected one, up or
    /// down: half a point for an account, more for what fluctuates more. Rounded assumptions.
    pub fn return_spread(self) -> f64 {
        match self {
            Risk::Account => 0.005,
            Risk::Mixed => 0.015,
            Risk::Stocks => 0.02,
            Risk::SingleStocks | Risk::Crypto | Risk::Speculative => 0.05,
        }
    }

    /// Share lost in a severe crash. Rounded assumptions, for comparison: Swiss stocks
    /// lost about 34 % in 2008, Bitcoin between 60 and 75 % in 2014, 2018 and 2022.
    pub fn crash_loss(self) -> f64 {
        match self {
            Risk::Account => 0.0,
            Risk::Mixed => 0.2,
            Risk::Stocks => 0.4,
            Risk::SingleStocks | Risk::Crypto | Risk::Speculative => 0.7,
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
    #[serde(deserialize_with = "amount")]
    pub balance: f64,
    /// Planned contribution in CHF per month.
    #[serde(deserialize_with = "amount")]
    pub monthly_contribution: f64,
    /// Day of the month the contribution is paid in, 1 to 31 (in shorter months the last day);
    /// None: unknown.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub contribution_day: Option<f64>,
    /// Expected annual return as a fraction, e.g. 0.07 for 7 %, before the costs.
    #[serde(deserialize_with = "amount")]
    pub expected_return: f64,
    /// What fund, securities account or manager take per year, as a fraction of the balance;
    /// None: nothing, or already taken off the return.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub costs: Option<f64>,
    /// Optional current unit price (e.g. BTC price) to project its development.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub unit_price: Option<f64>,
    /// How many units there are, e.g. 0.25 bitcoin; with the price they give the balance.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub units: Option<f64>,
    /// How strongly it fluctuates; None: estimated, see [`Asset::risk`].
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub risk: Option<Risk>,
}

impl Asset {
    /// What is left of the expected return after the costs: everything is calculated with it.
    pub fn net_return(&self) -> f64 {
        (self.expected_return - self.costs.unwrap_or(0.0)).max(-1.0)
    }

    /// The chosen risk, or the estimate.
    pub fn risk(&self) -> Risk {
        self.chosen_risk().unwrap_or_else(|| self.estimated_risk())
    }

    /// The risk someone chose, None if it is estimated.
    pub fn chosen_risk(&self) -> Option<Risk> {
        self.risk.map(|risk| match risk {
            Risk::Speculative if is_crypto_name(&self.name) => Risk::Crypto,
            Risk::Speculative => Risk::SingleStocks,
            risk => risk,
        })
    }

    pub fn estimated_risk(&self) -> Risk {
        estimate_risk(&self.name, self.category, self.expected_return)
    }
}

/// Crypto by the name, otherwise from the expected return: more return mostly comes with
/// more fluctuation. Never `SingleStocks`; only the person can know that.
pub fn estimate_risk(name: &str, category: AssetCategory, expected_return: f64) -> Risk {
    if category == AssetCategory::Cash {
        Risk::Account
    } else if is_crypto_name(name) {
        Risk::Crypto
    } else if expected_return <= 0.015 {
        Risk::Account
    } else if expected_return <= 0.04 {
        Risk::Mixed
    } else {
        Risk::Stocks
    }
}

/// Whether a name speaks of crypto, like «Bitcoin», «BTC Wallet» or «Kryptowährungen».
/// Short symbols only count as a whole word, so «Methode» is not ETH. Symbols that are
/// also common names or words (ADA, SOL, DOT) are left out.
pub fn is_crypto_name(name: &str) -> bool {
    const SYMBOLS: [&str; 10] = ["btc", "xbt", "eth", "ether", "xrp", "ltc", "bnb", "doge", "xmr", "bch"];
    const BEGINNINGS: [&str; 12] = [
        "krypto",
        "crypto",
        "bitcoin",
        "ethereum",
        "solana",
        "cardano",
        "ripple",
        "litecoin",
        "dogecoin",
        "polkadot",
        "monero",
        "chainlink",
    ];
    name.to_lowercase()
        .split(|c: char| !c.is_alphanumeric())
        .any(|word| SYMBOLS.contains(&word) || BEGINNINGS.iter().any(|b| word.starts_with(b)))
}

/// Actual figures of a past year, keyed by asset id.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct YearEndSnapshot {
    pub year: i32,
    /// Balance at the end of the year.
    #[serde(deserialize_with = "amounts")]
    pub balances: Amounts,
    /// Net amount paid in during the year (negative = withdrawn).
    /// Missing in files written before contributions existed.
    #[serde(default, deserialize_with = "amounts")]
    pub contributions: Amounts,
}

/// Whether the person still works and saves for retirement, or lives off the wealth.
/// One plan serves both: assets and history stay when the phase changes.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Phase {
    #[default]
    Working,
    Retired,
}

impl Phase {
    fn is_working(&self) -> bool {
        *self == Phase::Working
    }
}

/// The age from which the AHV pays the full pension. It can be drawn from 63 on for a lifelong
/// cut of 6.8 % a year; the app assumes that nobody does.
pub const AHV_AGE: i32 = 65;
/// The earliest age a Pensionskasse pays a pension.
pub const PENSION_FUND_MIN_AGE: i32 = 58;
/// The earliest age a vested benefits account pays out.
pub const VESTED_BENEFITS_AGE: i32 = 60;

/// The age a plan in retirement reaches to, unless the person chooses another.
pub const DEFAULT_PLAN_UNTIL_AGE: i32 = 95;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Assumptions {
    #[serde(deserialize_with = "amount")]
    pub current_year: f64,
    /// First year in retirement; the projection runs until the year before.
    #[serde(deserialize_with = "amount")]
    pub retirement_year: f64,
    /// Whether `retirement_year` is assumed and follows the birth year; false once someone
    /// chose a year, and in plans from before the field existed.
    #[serde(default, skip_serializing_if = "is_no")]
    pub retirement_year_assumed: bool,
    #[serde(deserialize_with = "amount")]
    pub monthly_net_salary: f64,
    /// Number of salary payments per year (13 with a 13th month salary).
    #[serde(deserialize_with = "amount")]
    pub salary_payments_per_year: f64,
    /// Safe withdrawal rate in retirement, e.g. 0.04.
    #[serde(deserialize_with = "amount")]
    pub withdrawal_rate: f64,
    /// Expected annual inflation, e.g. 0.02.
    #[serde(deserialize_with = "amount")]
    pub inflation: f64,
    /// AHV pension per month in today's money; None: estimated from the salary.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ahv_monthly: Option<f64>,
    /// Pensionskasse pension per month in francs of the year of retirement, as on the
    /// PK-Ausweis; None: estimated from the salary. In retirement: the pension paid today.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pension_fund_monthly: Option<f64>,
    /// A full career without gaps: the estimates of both pensions count in full. Off by
    /// default, the cautious case. Only in files where it is on.
    #[serde(default, skip_serializing_if = "is_no")]
    pub full_career: bool,
    /// Self-employed without a Pensionskasse: more may go into the pillar 3a, and no PK
    /// pension is estimated. Only in files where it is on, too.
    #[serde(default, skip_serializing_if = "is_no")]
    pub without_pension_fund: bool,
    /// Required retirement income as share of the net salary (averaged over the year), e.g. 0.8.
    #[serde(deserialize_with = "amount")]
    pub target_replacement_rate: f64,
    /// Whether the monthly contributions rise with inflation each year;
    /// otherwise they stay the same amount until retirement.
    #[serde(default)]
    pub contributions_grow_with_inflation: bool,
    /// Whether the emergency fund is topped up each year until retirement to keep its purchasing
    /// power, on top of the contributions. Only in files where it is on.
    #[serde(default, skip_serializing_if = "is_no")]
    pub emergency_fund_grows_with_inflation: bool,
    /// Not in files of people who work, so those stay as they were before the field existed.
    #[serde(default, skip_serializing_if = "Phase::is_working")]
    pub phase: Phase,
    /// Needed in retirement, for the ages; in working life for the assumed retirement year.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub birth_year: Option<f64>,
    /// In retirement: taken from the wealth per month in today's money. With the pensions
    /// it is what the person lives on; see [`crate::drawdown::need_monthly`].
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub monthly_withdrawal: Option<f64>,
    /// In retirement: the withdrawal stays the same in francs. Otherwise it rises so that
    /// the person can always afford the same. Only in files where it is on.
    #[serde(default, skip_serializing_if = "is_no")]
    pub withdrawal_stays_same: bool,
    /// In retirement before 65: the AHV pension entered is not paid yet, see
    /// [`Assumptions::ahv_start_year`]. Only in files where it is on.
    #[serde(default, skip_serializing_if = "is_no")]
    pub ahv_starts_later: bool,
    /// Until retirement the yearly tax on wealth is paid out of the wealth, see
    /// [`crate::wealth_tax`]. Otherwise out of the salary. Only in files where it is on.
    #[serde(default, skip_serializing_if = "is_no")]
    pub wealth_tax_from_wealth: bool,
    /// Where taxes are paid, e.g. `ZH`; None: the average of all cantons.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub canton: Option<String>,
    /// Over how many years the pillar 3a is drawn, one account a year; None: all at once.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pillar3a_payout_years: Option<f64>,
    /// In retirement, only in plans from when the need was entered instead of the
    /// withdrawal: spending per month in today's money, averaged over the year.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub monthly_need: Option<f64>,
    /// In retirement: the age the figures reach to; None: [`DEFAULT_PLAN_UNTIL_AGE`].
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub plan_until_age: Option<f64>,
}

fn is_no(value: &bool) -> bool {
    !value
}

impl Assumptions {
    /// Years as integers; only meaningful for a validated plan.
    pub fn current_year(&self) -> i32 {
        self.current_year as i32
    }

    pub fn retirement_year(&self) -> i32 {
        self.retirement_year as i32
    }

    pub fn canton(&self) -> Option<&'static Canton> {
        self.canton.as_deref().and_then(Canton::from_key)
    }

    /// Whether the tax on wealth is deducted: in retirement it is part of what the person lives on.
    pub fn pays_wealth_tax(&self) -> bool {
        self.wealth_tax_from_wealth && !self.is_retired()
    }

    pub fn pillar3a_payout_years(&self) -> i32 {
        self.pillar3a_payout_years.map_or(1, |years| years as i32).max(1)
    }

    /// The age in the first year of retirement; None without a birth year.
    pub fn retirement_age(&self) -> Option<i32> {
        self.birth_year.filter(|y| y.is_finite()).map(|birth| self.retirement_year() - birth as i32)
    }

    /// The first year with an AHV pension: at 65. None without a birth year.
    pub fn ahv_start_year(&self) -> Option<i32> {
        self.birth_year.filter(|y| y.is_finite()).map(|birth| birth as i32 + AHV_AGE)
    }

    /// The first year with a PK pension: the year of retirement, but a Pensionskasse pays from
    /// 58 at the earliest. Who stops before that has the money in a vested benefits account
    /// (Freizügigkeit), which pays from 60.
    pub fn pension_fund_start_year(&self) -> i32 {
        match self.retirement_age() {
            Some(age) if age < PENSION_FUND_MIN_AGE => self.retirement_year() + VESTED_BENEFITS_AGE - age,
            _ => self.retirement_year(),
        }
    }

    pub fn plan_until_age(&self) -> i32 {
        // Someone older than the default still gets some years to look at.
        let age = self.birth_year.map_or(0, |year| self.current_year() - year as i32);
        self.plan_until_age.map_or(DEFAULT_PLAN_UNTIL_AGE.max(age + 5), |age| age as i32)
    }

    pub fn is_retired(&self) -> bool {
        self.phase == Phase::Retired
    }
}

impl FinancialPlan {
    /// Planned payments into all pillar 3a assets per year.
    pub fn pillar3a_yearly_contribution(&self) -> f64 {
        self.assets
            .iter()
            .filter(|a| a.category == AssetCategory::Pillar3a)
            .map(|a| a.monthly_contribution * 12.0)
            .sum()
    }

    /// Most that may be paid into the pillar 3a in the plan's year.
    pub fn pillar3a_max_yearly(&self) -> f64 {
        let a = &self.assumptions;
        limits_of(a.current_year())
            .pillar3a_max_for(a.without_pension_fund, a.monthly_net_salary * a.salary_payments_per_year)
    }

    /// How much the planned pillar 3a payments exceed the yearly maximum, if they do.
    pub fn pillar3a_excess(&self) -> Option<f64> {
        let excess = self.pillar3a_yearly_contribution() - self.pillar3a_max_yearly();
        (excess > 0.5).then_some(excess)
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
    TargetReplacementRate,
}

impl AssumptionField {
    pub const ALL: [AssumptionField; 7] = [
        Self::CurrentYear,
        Self::RetirementYear,
        Self::MonthlyNetSalary,
        Self::SalaryPaymentsPerYear,
        Self::WithdrawalRate,
        Self::Inflation,
        Self::TargetReplacementRate,
    ];

    /// The label of the input, also used in messages.
    pub fn label(self) -> &'static str {
        match self {
            Self::CurrentYear => tr("Aktuelles Jahr", "Current year"),
            Self::RetirementYear => tr("Pensionierungsjahr", "Year of retirement"),
            Self::MonthlyNetSalary => tr("Lohn netto / Monat", "Net salary / month"),
            Self::SalaryPaymentsPerYear => tr("Monatslöhne pro Jahr", "Monthly salaries per year"),
            Self::WithdrawalRate => tr("Entnahmerate", "Withdrawal rate"),
            Self::Inflation => tr("Inflation", "Inflation"),
            Self::TargetReplacementRate => tr("Nötige Rente (vom Lohn)", "Pension needed (of salary)"),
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
    /// Day of the month, from 1.
    pub day: u32,
}

impl CalendarDate {
    pub fn new(year: i32, month: u32, day: u32) -> Self {
        Self { year, month, day }
    }

    pub fn is_last_of_year(self) -> bool {
        self.month == 12 && self.day == 31
    }

    /// Whether a plan can be in this year today: on the last day of a year it
    /// may be closed already, and the plan is in the next one.
    pub fn is_plan_year(self, year: i32) -> bool {
        year == self.year || (self.is_last_of_year() && year == self.year + 1)
    }
}
