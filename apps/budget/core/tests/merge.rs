//! Two devices change the same shared budget at the same time.

mod common;

use budget_core::*;
use common::{category, income, item, test_budget};

fn set_income_amount(b: &mut Budget, id: &str, amount: f64) {
    income_mut(b, id).unwrap().amount = amount;
}

fn set_category_name(b: &mut Budget, id: &str, name: &str) {
    category_mut(b, id).unwrap().name = name.into();
}

fn set_category_amount(b: &mut Budget, id: &str, amount: f64) {
    category_mut(b, id).unwrap().amount = amount;
}

fn set_item_name(b: &mut Budget, category: &str, id: &str, name: &str) {
    item_mut(b, category, id).unwrap().name = name.into();
}

fn set_item_amount(b: &mut Budget, category: &str, id: &str, amount: f64) {
    item_mut(b, category, id).unwrap().amount = amount;
}

#[test]
fn takes_what_only_one_side_changed() {
    let base = test_budget();
    let mut mine = base.clone();
    set_income_amount(&mut mine, "income-1", 5200.0);
    let mut theirs = base.clone();
    set_category_name(&mut theirs, "category-1", "Miete");
    set_item_amount(&mut theirs, "category-2", "item-1", 35.0);

    let merged = merge_budgets(&base, &mine, &theirs);
    assert_eq!(merged.incomes[0].amount, 5200.0);
    assert_eq!(merged.categories[0].name, "Miete");
    assert_eq!(merged.categories[1].items[0].amount, 35.0);
}

#[test]
fn mine_wins_where_both_changed_the_same_field() {
    let base = test_budget();
    let mut mine = base.clone();
    set_category_name(&mut mine, "category-1", "Wohnung");
    let mut theirs = base.clone();
    set_category_name(&mut theirs, "category-1", "Miete");
    set_category_amount(&mut theirs, "category-1", 1900.0);

    let merged = merge_budgets(&base, &mine, &theirs);
    assert_eq!((merged.categories[0].name.as_str(), merged.categories[0].amount), ("Wohnung", 1900.0));
}

#[test]
fn keeps_positions_both_sides_added_to_the_same_category() {
    let base = test_budget();
    let mut mine = base.clone();
    add_item(&mut mine, "category-2");
    // Both got the same id, as in versions before December 2026.
    mine.categories[1].items.last_mut().unwrap().id = "item-4".into();
    set_item_name(&mut mine, "category-2", "item-4", "Zeitung");
    let mut theirs = base.clone();
    add_item(&mut theirs, "category-2");
    theirs.categories[1].items.last_mut().unwrap().id = "item-4".into();
    set_item_name(&mut theirs, "category-2", "item-4", "Fitness");

    let merged = merge_budgets(&base, &mine, &theirs);
    let names: Vec<&str> = merged.categories[1].items.iter().map(|i| i.name.as_str()).collect();
    assert_eq!(names, ["Handy", "Streaming", "Fitness", "Zeitung"]);
    assert!(validate_budget(&merged).is_ok(), "ids stay unique");
}

#[test]
fn keeps_categories_both_sides_added_at_the_same_time() {
    let base = test_budget();
    let mut mine = base.clone();
    add_category(&mut mine);
    // Both got the same id, as in versions before December 2026.
    mine.categories.last_mut().unwrap().id = "category-4".into();
    set_category_name(&mut mine, "category-4", "Ferien");
    let mut theirs = base.clone();
    add_category(&mut theirs);
    theirs.categories.last_mut().unwrap().id = "category-4".into();
    set_category_name(&mut theirs, "category-4", "Auto");
    add_income(&mut theirs);

    let merged = merge_budgets(&base, &mine, &theirs);
    let names: Vec<&str> = merged.categories.iter().map(|c| c.name.as_str()).collect();
    assert_eq!(names, ["Wohnen", "Abos", "Sparen", "Auto", "Ferien"]);
    assert_eq!(merged.incomes.len(), 2);
    assert!(validate_budget(&merged).is_ok(), "ids stay unique");
}

#[test]
fn removals_win_over_untouched_entries_but_not_over_changes() {
    let base = test_budget();
    let mut mine = base.clone();
    remove_category(&mut mine, "category-3");
    remove_item(&mut mine, "category-2", "item-2");
    let mut theirs = base.clone();
    set_item_amount(&mut theirs, "category-2", "item-2", 25.0);

    let merged = merge_budgets(&base, &mine, &theirs);
    assert_eq!(merged.categories.len(), 2);
    // I removed «Streaming», they changed it: removing was my change, so it wins.
    assert_eq!(merged.categories[1].items, [item("item-1", "Handy", 30.0)]);
}

#[test]
fn their_order_counts_for_moved_entries() {
    let base = test_budget();
    let mine = base.clone();
    let mut theirs = base.clone();
    move_category(&mut theirs, "category-3", -1);
    let merged = merge_budgets(&base, &mine, &theirs);
    let ids: Vec<&str> = merged.categories.iter().map(|c| c.id.as_str()).collect();
    assert_eq!(ids, ["category-1", "category-3", "category-2"]);
}

#[test]
fn my_order_counts_when_i_moved_entries() {
    let ids = |b: &Budget| b.categories.iter().map(|c| c.id.clone()).collect::<Vec<_>>();
    let base = test_budget();
    let mut mine = base.clone();
    move_category(&mut mine, "category-3", -2);
    move_item(&mut mine, "category-2", "item-2", -1);
    let mut theirs = base.clone();
    set_category_name(&mut theirs, "category-1", "Miete");
    theirs.categories.insert(1, category("category-9", "Neu", 10.0, vec![]));
    let merged = merge_budgets(&base, &mine, &theirs);
    // Their new one stays behind the one it followed.
    assert_eq!(ids(&merged), ["category-3", "category-1", "category-9", "category-2"]);
    assert_eq!(merged.categories[1].name, "Miete");
    assert_eq!(merged.categories[3].items[0].id, "item-2");

    // Undoing a move takes only the move back.
    let mut later = mine.clone();
    set_category_amount(&mut later, "category-1", 5.0);
    let undone = merge_budgets(&mine, &base, &later);
    assert_eq!(ids(&undone), ids(&base));
    assert_eq!(undone.categories[0].amount, 5.0);

    // Removing or adding is not moving: their order stays.
    let mut removed = base.clone();
    remove_category(&mut removed, "category-1");
    let mut moved = base.clone();
    move_category(&mut moved, "category-3", -1);
    assert_eq!(ids(&merge_budgets(&base, &removed, &moved)), ["category-3", "category-2"]);
}

#[test]
fn identical_changes_on_both_sides_are_taken_once() {
    let base = Budget { incomes: vec![income("income-1", "Lohn", 5000.0)], categories: vec![], reserved: vec![] };
    let mut both = base.clone();
    both.categories.push(category("category-1", "Wohnen", 1800.0, vec![]));
    assert_eq!(merge_budgets(&base, &both, &both), both);
}

#[test]
fn keeps_a_new_name_and_a_new_amount_of_the_same_entry() {
    let base = test_budget();
    let (mut mine, mut theirs) = (base.clone(), base.clone());
    set_item_name(&mut mine, "category-2", "item-1", "Handy-Abo");
    set_item_amount(&mut theirs, "category-2", "item-1", 35.0);
    income_mut(&mut mine, "income-1").unwrap().name = "Lohn Anna".into();
    set_income_amount(&mut theirs, "income-1", 5200.0);

    let merged = merge_budgets(&base, &mine, &theirs);
    let item = &merged.categories[1].items[0];
    assert_eq!((item.name.as_str(), item.amount), ("Handy-Abo", 35.0));
    assert_eq!((merged.incomes[0].name.as_str(), merged.incomes[0].amount), ("Lohn Anna", 5200.0));
}

#[test]
fn positions_added_to_different_categories_at_the_same_time_get_different_ids() {
    use spaces_core::SpaceDocument;
    let mut base = budget_core::Budget::default();
    budget_core::add_category(&mut base);
    budget_core::add_category(&mut base);
    // The same id in both, as in versions before December 2026.
    let with_item = |index: usize| {
        let mut budget = base.clone();
        budget_core::add_item(&mut budget, &base.categories[index].id);
        budget.categories[index].items[0].id = "item-1".into();
        budget
    };
    let merged = budget_core::merge_budgets(&base, &with_item(0), &with_item(1));
    assert!(merged.categories.iter().all(|c| c.items.len() == 1));
    assert!(SpaceDocument::check(&merged).is_ok());
}

#[test]
fn a_new_category_never_mixes_with_one_deleted_just_before() {
    let mut base = create_empty_budget();
    add_category(&mut base);
    let deleted = base.categories[0].id.clone();
    let mut mine = base.clone();
    remove_category(&mut mine, &deleted);
    add_category(&mut mine);
    let added = mine.categories[0].id.clone();
    set_category_name(&mut mine, &added, "Ferien");
    // Meanwhile someone still works on the deleted one.
    let mut theirs = base.clone();
    set_category_amount(&mut theirs, &deleted, 700.0);

    let merged = merge_budgets(&base, &mine, &theirs);
    let category = merged.categories.iter().find(|c| c.id == added).unwrap();
    assert_eq!((category.name.as_str(), category.amount), ("Ferien", 0.0));
}
