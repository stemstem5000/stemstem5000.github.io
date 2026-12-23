mod common;

use budget_core::*;
use common::{assert_close, category, deficit_budget, item, test_budget};

#[test]
fn sums_incomes_categories_and_items() {
    let s = summarize_budget(&test_budget());
    assert_eq!(s.income, 5000.0);
    let totals: Vec<f64> = s.categories.iter().map(|c| c.total).collect();
    assert_eq!(totals, [1800.0, 50.5, 1000.0]);
    assert_eq!(s.expenses, 2850.5);
    assert_eq!(s.unassigned, 2149.5);
    assert_close(s.categories[0].share_of_income, 0.36);
}

#[test]
fn ignores_the_category_amount_once_it_has_items() {
    let budget = Budget { categories: vec![category("c", "X", 999.0, vec![item("i", "Y", 1.0)])], ..test_budget() };
    assert_eq!(summarize_budget(&budget).expenses, 1.0);
}

#[test]
fn reports_a_deficit_and_passes_all_reconciliation_checks() {
    let evaluation = evaluate_budget(&deficit_budget());
    assert_eq!(evaluation.monthly.summary.unassigned, -850.5);
    let check = |id: &str| evaluation.checks.iter().find(|c| c.id == id).unwrap().clone();
    assert!(!check("within-budget").passed);
    assert_eq!(check("within-budget").detail, "CHF\u{a0}850.5 mehr ausgegeben als eingenommen");
    assert!(check("reconciled").passed);
}

#[test]
fn describes_the_checks_in_swiss_format() {
    let checks = evaluate_budget(&test_budget()).checks;
    assert_eq!(checks[0].detail, "CHF\u{a0}5'000 pro Monat");
    assert_eq!(checks[1].detail, "CHF\u{a0}2'149.5 noch nicht verteilt");
    assert_eq!(checks[2].detail, "3 Kategorien");
    assert!(checks.iter().all(|c| c.passed));

    let mut empty = test_budget();
    add_category(&mut empty);
    let checks = evaluate_budget(&empty).checks;
    assert_eq!(checks[2].detail, "Ohne Betrag: Neue Kategorie");
}

#[test]
fn flows_from_the_single_income_directly_into_categories_items_and_the_rest() {
    let budget = test_budget();
    let flow = build_flow(&budget, &summarize_budget(&budget));
    let names: Vec<&str> = flow.nodes.iter().map(|n| n.name.as_str()).collect();
    assert_eq!(names[0], "Lohn");
    assert!(names.contains(&"Nicht verteilt"));
    assert!(!names.contains(&"Budget"));
    // Outflow of the income equals the income.
    let out: f64 = flow.links.iter().filter(|l| l.source == 0).map(|l| l.value).sum();
    assert_close(out, 5000.0);
    // Every link points to an existing node.
    assert!(flow.links.iter().all(|l| l.target < flow.nodes.len()));
}

#[test]
fn adds_a_hub_and_a_deficit_source_when_over_budget() {
    let budget = deficit_budget();
    let flow = build_flow(&budget, &summarize_budget(&budget));
    let hub = flow.nodes.iter().position(|n| n.kind == FlowNodeKind::Hub).unwrap();
    let deficit = flow.nodes.iter().position(|n| n.kind == FlowNodeKind::Deficit).unwrap();
    assert!(flow.links.contains(&FlowLink { source: deficit, target: hub, value: 850.5 }));
}

#[test]
fn is_empty_for_an_empty_budget() {
    let empty = Budget::default();
    assert_eq!(build_flow(&empty, &summarize_budget(&empty)), Flow::default());
}

#[test]
fn can_drop_the_item_level_for_narrow_screens() {
    let budget = test_budget();
    let flow = without_items(&build_flow(&budget, &summarize_budget(&budget)));
    let names: Vec<&str> = flow.nodes.iter().map(|n| n.name.as_str()).collect();
    assert_eq!(names, ["Lohn", "Wohnen", "Abos", "Sparen", "Nicht verteilt"]);
    assert!(flow.links.iter().all(|l| l.source == 0));
}
