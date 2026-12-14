//! Plausibility and consistency checks, re-run after every change.

use crate::format::format_amount;
use crate::math::{round_cents, sum};
use crate::summary::BudgetSummary;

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
            label: "Einkommen erfasst",
            passed: income > 0.0,
            detail: if income > 0.0 {
                format!("{} pro Monat", format_amount(income))
            } else {
                "Noch kein Einkommen eingetragen".to_owned()
            },
        },
        CheckResult {
            id: "within-budget",
            label: "Ausgaben im Rahmen",
            passed: within_budget,
            detail: if within_budget {
                format!("{} noch nicht verteilt", format_amount(unassigned))
            } else {
                format!("{} mehr ausgegeben als eingenommen", format_amount(-unassigned))
            },
        },
        CheckResult {
            id: "categories-filled",
            label: "Alle Kategorien mit Betrag",
            passed: empty.is_empty(),
            detail: if empty.is_empty() {
                format!("{} Kategorien", categories.len())
            } else {
                format!("Ohne Betrag: {}", empty.join(", "))
            },
        },
        CheckResult {
            id: "reconciled",
            label: "Summen stimmen",
            passed: reconciled,
            detail: "Kategorien + nicht verteilt = Einkommen".to_owned(),
        },
    ]
}
