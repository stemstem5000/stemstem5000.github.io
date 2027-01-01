//! Validation of user input. Every plan passes through here before it is
//! persisted or calculated, so derived figures always rest on consistent data.
//!
//! Field checks run first; the checks across fields (years, ids, history) only
//! run once every field is valid on its own.

use spaces_core::lang::tr;
use spaces_core::trf;
use std::collections::HashSet;

use serde::de::DeserializeOwned;
use serde_json::Value;

use crate::capital_tax::PAYOUT_YEARS;
use crate::emergency_fund::{shown_name, with_emergency_fund};
use crate::plan::{AssumptionField, FinancialPlan};

const MIN_YEAR: f64 = 1900.0;
const MAX_YEAR: f64 = 2200.0;
const MAX_PROJECTION_YEARS: i32 = 100;
/// Ages a plan in retirement may reach to.
const UNTIL_AGE: Range = Range { min: 50.0, max: 120.0, integer: true, unit: Unit::Plain };
const MAX_AMOUNT: f64 = 1e12;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ValidationIssue {
    /// Dotted path to the field, e.g. `assets.0.balance`.
    pub path: String,
    pub message: String,
}

impl ValidationIssue {
    pub fn new(path: impl Into<String>, message: impl Into<String>) -> Self {
        Self { path: path.into(), message: message.into() }
    }
}

/// A valid, normalized plan (names trimmed), or everything that is wrong with it.
pub type ValidationResult = Result<FinancialPlan, Vec<ValidationIssue>>;

/// How a number is shown to the user, so messages use the same unit.
#[derive(Clone, Copy)]
enum Unit {
    Plain,
    Percent,
}

struct Range {
    min: f64,
    max: f64,
    integer: bool,
    unit: Unit,
}

const CHF: Range = Range { min: 0.0, max: f64::INFINITY, integer: false, unit: Unit::Plain };
const RATE: Range = Range { min: -1.0, max: 10.0, integer: false, unit: Unit::Percent };
const SHARE: Range = Range { min: 0.0, max: 10.0, integer: false, unit: Unit::Percent };
/// More is a slip of the decimal point.
const COSTS: Range = Range { min: 0.0, max: 0.1, integer: false, unit: Unit::Percent };
const YEAR: Range = Range { min: MIN_YEAR, max: MAX_YEAR, integer: true, unit: Unit::Plain };
const AMOUNT: Range = Range { min: 0.0, max: MAX_AMOUNT, integer: false, unit: Unit::Plain };
const CONTRIBUTION_DAY: Range = Range { min: 1.0, max: 31.0, integer: true, unit: Unit::Plain };
const CONTRIBUTION: Range = Range { min: -MAX_AMOUNT, max: MAX_AMOUNT, integer: false, unit: Unit::Plain };

fn show(value: f64, unit: Unit) -> String {
    match unit {
        Unit::Plain => format!("{value}"),
        Unit::Percent => format!("{} %", (value * 100.0 * 1e6).round() / 1e6),
    }
}

#[derive(Default)]
pub(crate) struct Issues(pub(crate) Vec<ValidationIssue>);

impl Issues {
    pub(crate) fn add(&mut self, path: impl Into<String>, message: impl Into<String>) {
        self.0.push(ValidationIssue::new(path, message));
    }

    fn number(&mut self, path: impl Into<String>, value: f64, range: &Range) {
        let message = if !value.is_finite() {
            tr("Muss eine Zahl sein", "Must be a number").to_owned()
        } else if range.integer && value.fract() != 0.0 {
            tr("Muss eine ganze Zahl sein", "Must be a whole number").to_owned()
        } else if value < range.min {
            trf!("Muss mindestens {} sein", "Must be at least {}", show(range.min, range.unit))
        } else if value > range.max {
            trf!("Darf höchstens {} sein", "Must be at most {}", show(range.max, range.unit))
        } else {
            return;
        };
        self.add(path, message);
    }

    /// Trims the text and checks its length; returns the trimmed text.
    pub(crate) fn text(&mut self, path: impl Into<String>, value: &str, max_chars: usize) -> String {
        let trimmed = value.trim();
        let length = trimmed.chars().count();
        if length == 0 {
            self.add(path, tr("Darf nicht leer sein", "Must not be empty"));
        } else if length > max_chars {
            self.add(path, trf!("Höchstens {max_chars} Zeichen", "At most {max_chars} characters"));
        }
        trimmed.to_owned()
    }
}

/// Whether contributions can be paid in on this day of the month.
pub(crate) fn is_contribution_day(day: f64) -> bool {
    day.fract() == 0.0 && (CONTRIBUTION_DAY.min..=CONTRIBUTION_DAY.max).contains(&day)
}

/// Checks a plan and returns it normalized (ids and names trimmed).
pub fn validate_plan(plan: &FinancialPlan) -> ValidationResult {
    let mut issues = Issues::default();
    let normalized = check_plan(plan, "", &mut issues);
    if issues.0.is_empty() { Ok(normalized) } else { Err(issues.0) }
}

/// Reads and checks a plan from raw JSON (e.g. a file or the browser storage).
pub fn validate_plan_value(value: Value) -> ValidationResult {
    let plan: FinancialPlan = deserialize(value, "").map_err(|issue| vec![issue])?;
    validate_plan(&plan)
}

/// Deserializes with the path of the first problem, e.g. `assets.0.balance`.
pub(crate) fn deserialize<T: DeserializeOwned>(value: Value, prefix: &str) -> Result<T, ValidationIssue> {
    serde_path_to_error::deserialize(value).map_err(|error| {
        use serde_path_to_error::Segment;
        let segments: Vec<String> = error
            .path()
            .iter()
            .filter_map(|segment| match segment {
                Segment::Seq { index } => Some(index.to_string()),
                Segment::Map { key } => Some(key.clone()),
                Segment::Enum { variant } => Some(variant.clone()),
                Segment::Unknown => None,
            })
            .collect();
        let message = trf!("Ungültiger Wert ({})", "Invalid value ({})", error.inner());
        ValidationIssue::new(join(prefix, &segments.join(".")), message)
    })
}

fn join(prefix: &str, path: &str) -> String {
    match (prefix.is_empty(), path.is_empty()) {
        (true, _) => path.to_owned(),
        (false, true) => prefix.to_owned(),
        (false, false) => format!("{prefix}.{path}"),
    }
}

/// Checks `plan` with all paths below `prefix`; returns the normalized plan, which
/// always has its emergency fund.
pub(crate) fn check_plan(plan: &FinancialPlan, prefix: &str, issues: &mut Issues) -> FinancialPlan {
    let at = |path: &str| join(prefix, path);
    let before = issues.0.len();
    let mut normalized = with_emergency_fund(plan.clone());

    let a = &plan.assumptions;
    issues.number(at("assumptions.currentYear"), a.current_year, &YEAR);
    issues.number(at("assumptions.retirementYear"), a.retirement_year, &YEAR);
    issues.number(at("assumptions.monthlyNetSalary"), a.monthly_net_salary, &CHF);
    let payments = Range { min: 12.0, max: 14.0, integer: true, unit: Unit::Plain };
    issues.number(at("assumptions.salaryPaymentsPerYear"), a.salary_payments_per_year, &payments);
    let withdrawal = Range { min: 0.0, max: 1.0, integer: false, unit: Unit::Percent };
    issues.number(at("assumptions.withdrawalRate"), a.withdrawal_rate, &withdrawal);
    issues.number(at("assumptions.inflation"), a.inflation, &RATE);
    // Optional in working life; in retirement there is nothing to estimate them from.
    for (key, value, range, missing) in [
        ("birthYear", a.birth_year, &YEAR, tr("Bitte gib dein Geburtsjahr ein", "Please enter your year of birth")),
        (
            "monthlyWithdrawal",
            a.monthly_withdrawal.or(a.monthly_need),
            &AMOUNT,
            tr(
                "Bitte gib ein, wie viel du pro Monat aus dem Vermögen nimmst (0, wenn nichts)",
                "Please enter how much you take from your wealth per month (0 if nothing)",
            ),
        ),
        (
            "ahvMonthly",
            a.ahv_monthly,
            &AMOUNT,
            tr(
                "Bitte gib deine AHV-Rente ein (0, wenn du keine bekommst)",
                "Please enter your AHV pension (0 if you do not get one)",
            ),
        ),
        (
            "pensionFundMonthly",
            a.pension_fund_monthly,
            &AMOUNT,
            tr(
                "Bitte gib deine PK-Rente ein (0, wenn du keine bekommst)",
                "Please enter your pension from the pension fund (0 if you do not get one)",
            ),
        ),
    ] {
        match value {
            Some(value) => issues.number(at(&format!("assumptions.{key}")), value, range),
            None if a.is_retired() => issues.add(at(&format!("assumptions.{key}")), missing),
            None => {}
        }
    }
    if let Some(age) = a.plan_until_age {
        issues.number(at("assumptions.planUntilAge"), age, &UNTIL_AGE);
    }
    if a.canton.is_some() && a.canton().is_none() {
        issues.add(at("assumptions.canton"), tr("Unbekannter Kanton", "Unknown canton"));
    }
    if let Some(years) = a.pillar3a_payout_years {
        let range = Range {
            min: f64::from(*PAYOUT_YEARS.start()),
            max: f64::from(*PAYOUT_YEARS.end()),
            integer: true,
            unit: Unit::Plain,
        };
        issues.number(at("assumptions.pillar3aPayoutYears"), years, &range);
    }
    issues.number(at("assumptions.targetReplacementRate"), a.target_replacement_rate, &SHARE);

    for (i, (asset, out)) in plan.assets.iter().zip(normalized.assets.iter_mut()).enumerate() {
        let at = |field: &str| at(&format!("assets.{i}.{field}"));
        out.id = issues.text(at("id"), &asset.id, 64);
        // The emergency fund already has its fixed name here.
        out.name = issues.text(at("name"), &out.name, 100);
        issues.number(at("balance"), asset.balance, &CHF);
        issues.number(at("monthlyContribution"), asset.monthly_contribution, &CHF);
        if let Some(day) = asset.contribution_day {
            issues.number(at("contributionDay"), day, &CONTRIBUTION_DAY);
        }
        issues.number(at("expectedReturn"), asset.expected_return, &RATE);
        if let Some(costs) = asset.costs {
            issues.number(at("costs"), costs, &COSTS);
        }
        if let Some(units) = asset.units {
            issues.number(at("units"), units, &AMOUNT);
        }
        if let Some(price) = asset.unit_price {
            if !price.is_finite() {
                issues.add(at("unitPrice"), tr("Muss eine Zahl sein", "Must be a number"));
            } else if price <= 0.0 {
                issues.add(at("unitPrice"), tr("Muss grösser als 0 sein", "Must be greater than 0"));
            }
        }
    }

    for (i, snapshot) in plan.history.iter().enumerate() {
        issues.number(at(&format!("history.{i}.year")), f64::from(snapshot.year), &YEAR);
        for (id, value) in &snapshot.balances {
            issues.number(at(&format!("history.{i}.balances.{id}")), *value, &CHF);
        }
        for (id, value) in &snapshot.contributions {
            issues.number(at(&format!("history.{i}.contributions.{id}")), *value, &CONTRIBUTION);
        }
    }

    if issues.0.len() == before {
        check_consistency(&normalized, &at, issues);
    }
    normalized
}

/// In retirement: the birth year is in the past, and the plan reaches beyond today.
fn check_ages(birth_year: i32, plan: &FinancialPlan, at: &dyn Fn(&str) -> String, issues: &mut Issues) {
    let age = plan.assumptions.current_year() - birth_year;
    if age < 0 {
        issues.add(
            at("assumptions.birthYear"),
            tr("Geburtsjahr muss vor dem aktuellen Jahr liegen", "Year of birth must be before the current year"),
        );
    } else if plan.assumptions.plan_until_age() <= age {
        issues.add(
            at("assumptions.planUntilAge"),
            trf!("Muss über deinem Alter ({age}) liegen", "Must be above your age ({age})"),
        );
    }
}

fn check_consistency(plan: &FinancialPlan, at: &dyn Fn(&str) -> String, issues: &mut Issues) {
    let current_year = plan.assumptions.current_year();
    if let (true, Some(birth_year)) = (plan.assumptions.is_retired(), plan.assumptions.birth_year) {
        check_ages(birth_year as i32, plan, at, issues);
    } else {
        let retirement_year = plan.assumptions.retirement_year();
        if retirement_year <= current_year {
            issues.add(
                at("assumptions.retirementYear"),
                tr(
                    "Pensionierungsjahr muss nach dem aktuellen Jahr liegen",
                    "Year of retirement must be after the current year",
                ),
            );
        }
        if retirement_year - current_year > MAX_PROJECTION_YEARS {
            issues.add(
                at("assumptions.retirementYear"),
                trf!(
                    "Projektion maximal {MAX_PROJECTION_YEARS} Jahre",
                    "Projection of at most {MAX_PROJECTION_YEARS} years"
                ),
            );
        }
    }

    let mut asset_ids = HashSet::new();
    for (i, asset) in plan.assets.iter().enumerate() {
        if !asset_ids.insert(asset.id.as_str()) {
            issues.add(
                at(&format!("assets.{i}.id")),
                trf!("Doppelte Anlage-ID \"{}\"", "Duplicate investment ID \"{}\"", asset.id),
            );
        }
    }

    let mut years = HashSet::new();
    for (i, snapshot) in plan.history.iter().enumerate() {
        if snapshot.year >= current_year {
            issues.add(
                at(&format!("history.{i}.year")),
                tr(
                    "Historische Werte müssen vor dem aktuellen Jahr liegen",
                    "Past values must be from before the current year",
                ),
            );
        }
        if !years.insert(snapshot.year) {
            issues.add(
                at(&format!("history.{i}.year")),
                trf!("Jahr {} ist doppelt erfasst", "Year {} is entered twice", snapshot.year),
            );
        }
        for (field, amounts) in [("balances", &snapshot.balances), ("contributions", &snapshot.contributions)] {
            for id in amounts.keys() {
                if !asset_ids.contains(id.as_str()) {
                    issues.add(
                        at(&format!("history.{i}.{field}.{id}")),
                        trf!("Unbekannte Anlage \"{id}\"", "Unknown investment \"{id}\""),
                    );
                }
            }
        }
    }
}

/// Where an issue is, in the words of the form: «Inflation», «ETF – Stand heute»,
/// «Historie 2024, ETF – Eingezahlt». Unknown paths are returned as they are.
pub fn describe_path(plan: &FinancialPlan, path: &str) -> String {
    let parts: Vec<&str> = path.split('.').collect();
    let asset_name = |index: Option<usize>, id: Option<&str>| {
        let asset = match (index, id) {
            (Some(i), _) => plan.assets.get(i),
            (None, Some(id)) => plan.assets.iter().find(|a| a.id == id),
            _ => None,
        };
        let position = index.or_else(|| plan.assets.iter().position(|a| Some(a.id.as_str()) == id));
        match (asset.map(|a| a.name.trim()), position) {
            (Some(name), _) if !name.is_empty() => shown_name(name).to_owned(),
            (_, Some(i)) => trf!("Anlage {}", "Investment {}", i + 1),
            _ => trf!("Anlage «{}»", "Investment “{}”", id.unwrap_or_default()),
        }
    };
    let described = match parts.as_slice() {
        ["assumptions", "canton"] => Some(tr("Kanton", "Canton").to_owned()),
        ["assumptions", "pillar3aPayoutYears"] => Some(tr("Bezug der Säule 3a", "Drawing the pillar 3a").to_owned()),
        ["assumptions", "ahvMonthly"] => Some(tr("AHV-Rente / Monat", "AHV pension / month").to_owned()),
        ["assumptions", "birthYear"] => Some(tr("Geburtsjahr", "Year of birth").to_owned()),
        ["assumptions", "monthlyWithdrawal"] => Some(tr("Entnahme / Monat", "Withdrawal / month").to_owned()),
        ["assumptions", "planUntilAge"] => Some(tr("Planen bis Alter", "Plan until age").to_owned()),
        ["assumptions", "pensionFundMonthly"] => Some(tr("PK-Rente / Monat", "Pension fund / month").to_owned()),
        ["assumptions", key] => {
            AssumptionField::ALL.into_iter().find(|f| f.key() == *key).map(|f| f.label().to_owned())
        }
        ["assets", index, field] => index.parse::<usize>().ok().map(|i| {
            let label = match *field {
                "name" => tr("Name", "Name"),
                "id" => tr("Kennung", "ID"),
                "category" => tr("Kategorie", "Category"),
                "balance" => tr("Stand heute", "Balance today"),
                "monthlyContribution" => tr("Sparen / Monat", "Savings / month"),
                "contributionDay" => tr("Einzahlungstag", "Day of payment"),
                "expectedReturn" => tr("Rendite p.a.", "Return per year"),
                "costs" => tr("Kosten p.a.", "Costs per year"),
                "units" => tr("Anzahl", "Number"),
                "risk" => tr("Schwankung", "Risk"),
                "unitPrice" => tr("Kurs", "Price"),
                other => other,
            };
            format!("{} – {label}", asset_name(Some(i), None))
        }),
        ["history", index, rest @ ..] => index.parse::<usize>().ok().and_then(|i| {
            let year = plan.history.get(i).map_or_else(|| trf!("Zeile {}", "Row {}", i + 1), |s| s.year.to_string());
            match rest {
                ["year"] => Some(trf!("Historie {year} – Jahr", "History {year} – year")),
                ["balances", id] => Some(trf!(
                    "Historie {year}, {} – Stand Ende Jahr",
                    "History {year}, {} – balance at end of year",
                    asset_name(None, Some(id))
                )),
                ["contributions", id] => Some(trf!(
                    "Historie {year}, {} – Eingezahlt",
                    "History {year}, {} – paid in",
                    asset_name(None, Some(id))
                )),
                _ => None,
            }
        }),
        _ => None,
    };
    described.unwrap_or_else(|| path.to_owned())
}
