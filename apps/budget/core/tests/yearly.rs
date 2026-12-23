mod common;

use budget_core::storage::{create_document, parse_document, serialize_document};
use budget_core::*;
use common::*;

fn with_reserved(entries: Vec<ReservedIncome>) -> Budget {
    Budget { reserved: entries, ..test_budget() }
}

#[test]
fn a_year_is_twelve_months() {
    let evaluation = evaluate_budget(&test_budget());
    let (month, year) = (evaluation.monthly.summary, evaluation.yearly.summary);
    assert_close(year.income, 60000.0);
    assert_close(year.expenses, 34206.0);
    assert_close(year.unassigned, month.unassigned * MONTHS);
    assert_close(year.assigned_share, month.assigned_share);
    assert_eq!(year.categories.len(), month.categories.len());
}

#[test]
fn reserved_income_counts_in_the_year_only_and_on_both_sides() {
    let budget = with_reserved(vec![reserved("reserved-1", "13. Monatslohn", 5000.0, "Steuern")]);
    let evaluation = evaluate_budget(&budget);
    let plain = evaluate_budget(&test_budget());
    assert_eq!(evaluation.monthly, plain.monthly);
    let year = evaluation.yearly.summary;
    assert_close(year.income, 65000.0);
    // Already spent, so nothing more is left over than without it.
    assert_close(year.unassigned, plain.yearly.summary.unassigned);
    let last = year.categories.last().unwrap();
    assert_eq!((last.name.as_str(), last.total, last.items[0].name.as_str()), ("Reserviert", 5000.0, "Steuern"));
    assert!(evaluation.yearly.flow.nodes.iter().any(|n| n.name == "13. Monatslohn"));
}

#[test]
fn reserved_income_is_grouped_by_purpose() {
    let entry = |id: &str, name: &str, purpose: &str| reserved(id, name, 5000.0, purpose);
    let year = yearly_budget(&with_reserved(vec![
        entry("a", "13. Monatslohn", "Steuern"),
        entry("b", "14. Monatslohn", "Steuern"),
        entry("c", "Bonus", ""),
        reserved("d", "Leer", 0.0, "Ferien"),
    ]));
    let items: Vec<_> = year.categories.last().unwrap().items.iter().map(|i| (i.name.as_str(), i.amount)).collect();
    assert_eq!(items, [("Steuern", 10000.0), ("Bonus", 5000.0)]);
}

#[test]
fn files_keep_reserved_income_and_stay_the_same_without() {
    let write = |b: Budget| serialize_document(&create_document("Test", b, "", "2026-12-23T08:00:00.000Z"));
    assert!(!write(test_budget()).contains("reserved"));
    let budget = with_reserved(vec![reserved("reserved-1", "13. Monatslohn", 5000.0, "Steuern")]);
    assert_eq!(parse_document(&write(budget.clone())).unwrap().revisions[0].budget, budget);
}

#[test]
fn checks_reserved_income() {
    let budget = with_reserved(vec![reserved("income-1", " ", -1.0, &"x".repeat(101))]);
    let issues = validate_budget(&budget).unwrap_err();
    let places: Vec<String> = issues.iter().map(|i| describe_path(&budget, &i.path)).collect();
    for expected in ["Name", "Betrag", "Reserviert für"] {
        assert!(places.contains(&format!("Reservierter Lohn 1 – {expected}")), "{expected} in {places:?}");
    }
    assert!(issues.iter().any(|i| i.path == "reserved.0.id"));
}

#[test]
fn adds_and_removes_reserved_income() {
    let mut b = test_budget();
    add_reserved(&mut b);
    add_reserved(&mut b);
    assert_eq!((b.reserved[0].id.as_str(), b.reserved[1].id.as_str()), ("reserved-1", "reserved-2"));
    reserved_mut(&mut b, "reserved-2").unwrap().amount = 100.0;
    remove_reserved(&mut b, "reserved-1");
    assert_eq!(b.reserved.len(), 1);
    assert_eq!(b.reserved[0].amount, 100.0);
}

#[test]
fn merges_reserved_income_of_two_devices() {
    let base = with_reserved(vec![reserved("reserved-1", "13. Monatslohn", 5000.0, "Steuern")]);
    let mut mine = base.clone();
    mine.reserved[0].amount = 5200.0;
    mine.reserved.push(reserved("reserved-2", "14. Monatslohn", 5200.0, ""));
    let mut theirs = base.clone();
    theirs.reserved[0].purpose = "Ferien".to_owned();
    theirs.reserved.push(reserved("reserved-2", "Bonus", 1000.0, ""));
    let merged = merge_budgets(&base, &mine, &theirs);
    assert_eq!((merged.reserved[0].amount, merged.reserved[0].purpose.as_str()), (5200.0, "Ferien"));
    // Both added one with the same id: both stay.
    assert_eq!(merged.reserved.len(), 3);
    assert!(validate_budget(&merged).is_ok());
}
