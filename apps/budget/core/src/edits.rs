//! Edit operations on a budget, applied in place.

use spaces_core::lang::tr;
use std::collections::HashSet;

use spaces_core::ids::new_id;

use crate::budget::{Budget, Category, ExpenseItem, Income, ReservedIncome};

pub fn create_empty_budget() -> Budget {
    Budget::default()
}

fn all_ids(budget: &Budget) -> HashSet<&str> {
    let incomes = budget.incomes.iter().map(|i| i.id.as_str());
    let categories = budget
        .categories
        .iter()
        .flat_map(|c| std::iter::once(c.id.as_str()).chain(c.items.iter().map(|i| i.id.as_str())));
    let reserved = budget.reserved.iter().map(|r| r.id.as_str());
    incomes.chain(categories).chain(reserved).collect()
}

/// The next counted id with the given prefix that is not used anywhere in the budget, for
/// merging; new entries get random ones.
pub(crate) fn next_id(budget: &Budget, prefix: &str) -> String {
    let ids = all_ids(budget);
    (1..).map(|n| format!("{prefix}-{n}")).find(|id| !ids.contains(id.as_str())).expect("unbounded")
}

/// Moves the element at `index` by `delta` places, the ones between make room; out of bounds does nothing.
fn move_within<T>(list: &mut [T], index: Option<usize>, delta: isize) {
    let Some(index) = index else { return };
    let target = index as isize + delta;
    if target < 0 || target as usize >= list.len() {
        return;
    }
    let target = target as usize;
    if index < target {
        list[index..=target].rotate_left(1);
    } else {
        list[target..=index].rotate_right(1);
    }
}

// Incomes

pub fn add_income(budget: &mut Budget) {
    let name = if budget.incomes.is_empty() { tr("Lohn", "Salary") } else { tr("Weiteres Einkommen", "Other income") };
    let id = new_id("income");
    budget.incomes.push(Income { id, name: name.to_owned(), amount: 0.0 });
}

pub fn income_mut<'a>(budget: &'a mut Budget, id: &str) -> Option<&'a mut Income> {
    budget.incomes.iter_mut().find(|income| income.id == id)
}

pub fn remove_income(budget: &mut Budget, id: &str) {
    budget.incomes.retain(|income| income.id != id);
}

// Reserved income

pub fn add_reserved(budget: &mut Budget) {
    let name = if budget.reserved.is_empty() {
        tr("13. Monatslohn", "13th monthly salary")
    } else {
        tr("Weiterer Lohn", "Another salary")
    };
    let id = new_id("reserved");
    budget.reserved.push(ReservedIncome { id, name: name.to_owned(), amount: 0.0, purpose: String::new() });
}

pub fn reserved_mut<'a>(budget: &'a mut Budget, id: &str) -> Option<&'a mut ReservedIncome> {
    budget.reserved.iter_mut().find(|reserved| reserved.id == id)
}

pub fn remove_reserved(budget: &mut Budget, id: &str) {
    budget.reserved.retain(|reserved| reserved.id != id);
}

// Categories

pub fn add_category(budget: &mut Budget) {
    let id = new_id("category");
    budget.categories.push(Category {
        id,
        name: tr("Neue Kategorie", "New category").to_owned(),
        amount: 0.0,
        items: Vec::new(),
    });
}

pub fn category_mut<'a>(budget: &'a mut Budget, id: &str) -> Option<&'a mut Category> {
    budget.categories.iter_mut().find(|category| category.id == id)
}

pub fn remove_category(budget: &mut Budget, id: &str) {
    budget.categories.retain(|category| category.id != id);
}

pub fn move_category(budget: &mut Budget, id: &str, delta: isize) {
    let index = budget.categories.iter().position(|c| c.id == id);
    move_within(&mut budget.categories, index, delta);
}

// Items

/// Adds an item. The first item of a category takes over the category's own
/// amount, so splitting a category into items does not change its total.
pub fn add_item(budget: &mut Budget, category_id: &str) {
    let id = new_id("item");
    let Some(category) = category_mut(budget, category_id) else { return };
    let is_first = category.items.is_empty();
    let item = ExpenseItem {
        id,
        name: if is_first { category.name.clone() } else { tr("Neue Position", "New item").to_owned() },
        amount: if is_first { category.amount } else { 0.0 },
    };
    category.amount = 0.0;
    category.items.push(item);
}

pub fn item_mut<'a>(budget: &'a mut Budget, category_id: &str, item_id: &str) -> Option<&'a mut ExpenseItem> {
    category_mut(budget, category_id)?.items.iter_mut().find(|item| item.id == item_id)
}

/// Removes an item. Removing the last one keeps its amount as the category's own amount.
pub fn remove_item(budget: &mut Budget, category_id: &str, item_id: &str) {
    let Some(category) = category_mut(budget, category_id) else { return };
    let removed = category.items.iter().find(|item| item.id == item_id).map_or(0.0, |item| item.amount);
    category.items.retain(|item| item.id != item_id);
    category.amount = if category.items.is_empty() { removed } else { 0.0 };
}

pub fn move_item(budget: &mut Budget, category_id: &str, item_id: &str, delta: isize) {
    let Some(category) = category_mut(budget, category_id) else { return };
    let index = category.items.iter().position(|i| i.id == item_id);
    move_within(&mut category.items, index, delta);
}
