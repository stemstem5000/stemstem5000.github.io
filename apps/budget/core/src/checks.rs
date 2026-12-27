//! Plausibility and consistency checks, re-run after every change.

use crate::format::format_amount;
use crate::math::{round_cents, sum};
use crate::summary::BudgetSummary;
use spaces_core::lang::tr;
use spaces_core::trf;

#[derive(Clone, Debug, PartialEq)]
pub struct CheckResult {
    pub id: &'static str,
    pub label: &'static str,
    pub passed: bool,
    pub detail: String,
}

pub fn run_checks(summary: &BudgetSummary) -> Vec<CheckResult> {
    let BudgetSummary { income, expenses, unassigned, categories, .. } = summary;
    let (income, expenses, unassigned) = (*income, *expenses, *unassigned);
    let empty: Vec<&str> = categories.iter().filter(|c| c.total <= 0.0).map(|c| c.name.as_str()).collect();
    let reconciled = round_cents(sum(categories.iter().map(|c| c.total)) + unassigned) == income;
    let within_budget = expenses <= income;

    vec![
        CheckResult {
            id: "income",
            label: tr("Einkommen erfasst", "Income entered"),
            passed: income > 0.0,
            detail: if income > 0.0 {
                trf!("{} pro Monat", "{} per month", format_amount(income))
            } else {
                tr("Noch kein Einkommen eingetragen", "No income entered yet").to_owned()
            },
        },
        CheckResult {
            id: "within-budget",
            label: tr("Ausgaben im Rahmen", "Spending within budget"),
            passed: within_budget,
            detail: if within_budget {
                trf!("{} noch nicht verteilt", "{} not allocated yet", format_amount(unassigned))
            } else {
                trf!("{} mehr ausgegeben als eingenommen", "{} more spent than earned", format_amount(-unassigned))
            },
        },
        CheckResult {
            id: "categories-filled",
            label: tr("Alle Kategorien mit Betrag", "All categories have an amount"),
            passed: empty.is_empty(),
            detail: if empty.is_empty() {
                trf!("{} Kategorien", "{} categories", categories.len())
            } else {
                trf!("Ohne Betrag: {}", "Without an amount: {}", empty.join(", "))
            },
        },
        CheckResult {
            id: "reconciled",
            label: tr("Summen stimmen", "Totals match"),
            passed: reconciled,
            detail: tr("Kategorien + nicht verteilt = Einkommen", "Categories + not allocated = income").to_owned(),
        },
    ]
}
