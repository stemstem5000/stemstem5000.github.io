mod common;

use budget_core::*;
use common::{category, income, test_budget};
use serde_json::json;

#[test]
fn creates_unique_ids() {
    let mut b = create_empty_budget();
    add_category(&mut b);
    add_category(&mut b);
    add_income(&mut b);
    let first = b.categories[0].id.clone();
    add_item(&mut b, &first);
    assert!(validate_budget(&b).is_ok());
    assert_eq!(b.incomes[0].name, "Lohn");
    add_income(&mut b);
    assert_eq!(b.incomes[1].name, "Weiteres Einkommen");
}

#[test]
fn keeps_the_total_when_a_category_is_split_into_items_and_merged_back() {
    let mut split = test_budget();
    add_item(&mut split, "category-1");
    assert_eq!(split.categories[0].items.len(), 1);
    assert_eq!(split.categories[0].items[0].name, "Wohnen");
    assert_eq!(summarize_budget(&split).expenses, summarize_budget(&test_budget()).expenses);

    let item_id = split.categories[0].items[0].id.clone();
    remove_item(&mut split, "category-1", &item_id);
    assert_eq!(split.categories[0], category("category-1", "Wohnen", 1800.0, vec![]));
}

#[test]
fn moves_categories_and_items_within_bounds() {
    let mut b = test_budget();
    move_category(&mut b, "category-1", 1);
    let ids: Vec<&str> = b.categories.iter().map(|c| c.id.as_str()).collect();
    assert_eq!(ids, ["category-2", "category-1", "category-3"]);

    // Several places at once: the others keep their order.
    move_category(&mut b, "category-3", -2);
    let ids: Vec<&str> = b.categories.iter().map(|c| c.id.as_str()).collect();
    assert_eq!(ids, ["category-3", "category-2", "category-1"]);
    move_category(&mut b, "category-3", 2);
    let ids: Vec<&str> = b.categories.iter().map(|c| c.id.as_str()).collect();
    assert_eq!(ids, ["category-2", "category-1", "category-3"]);

    let mut unchanged = test_budget();
    move_category(&mut unchanged, "category-1", 3);
    move_category(&mut unchanged, "category-1", -1);
    assert_eq!(unchanged, test_budget());

    let mut items = test_budget();
    move_item(&mut items, "category-2", "item-2", -1);
    assert_eq!(items.categories[1].items[0].id, "item-2");
}

#[test]
fn edits_and_removes_entries() {
    let mut b = test_budget();
    income_mut(&mut b, "income-1").unwrap().amount = 6000.0;
    item_mut(&mut b, "category-2", "item-1").unwrap().name = "Natel".into();
    remove_category(&mut b, "category-3");
    remove_income(&mut b, "missing");
    assert_eq!(b.incomes, vec![income("income-1", "Lohn", 6000.0)]);
    assert_eq!(b.categories[1].items[0].name, "Natel");
    assert_eq!(b.categories.len(), 2);
}

#[test]
fn rejects_negative_amounts_empty_names_and_duplicate_ids() {
    let bad = json!({
        "incomes": [{ "id": "a", "name": "", "amount": -1 }],
        "categories": [{ "id": "a", "name": "X", "amount": 0, "items": [] }],
    });
    let issues = validate_budget_value(bad).unwrap_err();
    let paths: Vec<&str> = issues.iter().map(|i| i.path.as_str()).collect();
    for expected in ["incomes.0.name", "incomes.0.amount", "categories.0.id"] {
        assert!(paths.contains(&expected), "{expected} missing in {paths:?}");
    }
}

#[test]
fn reports_unfinished_amounts_at_their_field() {
    let mut b = test_budget();
    b.categories[1].items[1].amount = f64::NAN;
    let issues = validate_budget(&b).unwrap_err();
    assert_eq!(issues[0].path, "categories.1.items.1.amount");
    assert_eq!(issues[0].message, "Zahl erwartet");

    // An empty field kept as null in the browser storage reads back the same way.
    let stored = serde_json::to_value(&b).unwrap();
    assert_eq!(validate_budget_value(stored).unwrap_err(), issues);
}

#[test]
fn trims_names_and_ids() {
    let mut b = test_budget();
    b.incomes[0].name = "  Lohn ".into();
    assert_eq!(validate_budget(&b).unwrap().incomes[0].name, "Lohn");
}

#[test]
fn issues_are_described_in_the_words_of_the_form() {
    let budget: budget_core::Budget = serde_json::from_value(serde_json::json!({
        "incomes": [{ "id": "a", "name": "Lohn", "amount": 5000.0 }],
        "categories": [{ "id": "b", "name": "Wohnen", "amount": 0.0, "items": [{ "id": "c", "name": " ", "amount": 1.0 }] }]
    }))
    .unwrap();
    let describe = |path: &str| budget_core::describe_path(&budget, path);
    assert_eq!(describe("incomes.0.amount"), "Lohn – Betrag");
    assert_eq!(describe("categories.0.name"), "Wohnen – Name");
    assert_eq!(describe("categories.0.items.0.amount"), "Wohnen, Position 1 – Betrag");
    assert_eq!(describe("categories.7.amount"), "Kategorie 8 – Betrag");
    assert_eq!(describe("something.else"), "something.else");
}

#[test]
fn a_new_budget_is_named_after_its_year() {
    assert_eq!(budget_core::suggested_name("2027-03-01"), "Budget 2027");
    assert_eq!(budget_core::suggested_name("2026-12-23T10:00:00.000Z"), "Budget 2027");
}
