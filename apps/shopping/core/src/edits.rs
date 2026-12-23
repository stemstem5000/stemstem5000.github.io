//! Edit operations on a shopping list.

use crate::catalog::article_key;
use crate::model::{Article, Department, Item, OTHER, ShoppingList};
use crate::quantity::{parse_entry, parse_quantity};
use crate::validation::{MAX_ARTICLES, MAX_NAME_LENGTH, MAX_UNIT_LENGTH};

fn shortened(text: &str, max: usize) -> String {
    text.chars().take(max).collect::<String>().trim().to_owned()
}

/// Splits several articles typed at once at their commas, but not «1,5 l Milch».
pub fn split_entries(text: &str) -> Vec<String> {
    let chars: Vec<char> = text.chars().collect();
    let is_digit = |i: Option<usize>| i.and_then(|i| chars.get(i)).is_some_and(char::is_ascii_digit);
    let mut entries = vec![String::new()];
    for (i, c) in chars.iter().enumerate() {
        let separates = *c == '\n' || (*c == ',' && !(is_digit(i.checked_sub(1)) && is_digit(Some(i + 1))));
        if separates {
            entries.push(String::new());
        } else {
            entries.last_mut().expect("never empty").push(*c);
        }
    }
    entries.iter().map(|e| e.trim().to_owned()).filter(|e| !e.is_empty()).collect()
}

/// Puts what was typed on the list. Returns the names of articles that were
/// on it already: without a quantity there is nothing to add.
pub fn add_entries(list: &mut ShoppingList, text: &str, mut new_id: impl FnMut() -> String) -> Vec<String> {
    let mut already = vec![];
    for entry in split_entries(text) {
        let (quantity, name) = parse_entry(&entry);
        let name = shortened(&name, MAX_NAME_LENGTH);
        if quantity.amount.is_none() && list.is_open(&name) {
            already.push(name);
            continue;
        }
        list.items.push(Item { id: new_id(), name, amount: quantity.amount, unit: quantity.unit, done: false });
    }
    already
}

/// Ticks a line off, or puts it back on the list.
pub fn set_done(list: &mut ShoppingList, key: &str, done: bool) {
    for item in list.items.iter_mut().filter(|i| i.done != done && i.key() == key) {
        item.done = done;
    }
}

pub fn remove_group(list: &mut ShoppingList, key: &str, done: bool) {
    list.items.retain(|i| i.done != done || i.key() != key);
}

/// Changes a line. A new quantity stands for all of its items, so they become one.
pub fn edit_group(list: &mut ShoppingList, key: &str, done: bool, name: &str, quantity: Option<&str>) {
    let name = shortened(name, MAX_NAME_LENGTH);
    let in_group = |i: &Item| i.done == done && i.key() == key;
    let Some(first) = list.items.iter().find(|i| in_group(i)).map(|i| i.id.clone()) else { return };
    if quantity.is_some() {
        list.items.retain(|i| !in_group(i) || i.id == first);
    }
    for item in list.items.iter_mut().filter(|i| i.done == done && i.key() == key) {
        if !name.is_empty() {
            item.name.clone_from(&name);
        }
        if let Some(text) = quantity {
            let quantity = parse_quantity(text);
            item.amount = quantity.amount;
            item.unit = shortened(&quantity.unit, MAX_UNIT_LENGTH);
        }
    }
}

fn article_mut<'a>(list: &'a mut ShoppingList, name: &str) -> &'a mut Article {
    let key = article_key(name);
    let index = list.articles.iter().position(|a| article_key(&a.name) == key).unwrap_or_else(|| {
        list.articles.push(Article { name: name.trim().to_owned(), department: None, bought: 0 });
        list.articles.len() - 1
    });
    &mut list.articles[index]
}

/// Moves an article to a department, from now on.
pub fn set_department(list: &mut ShoppingList, name: &str, department: &str) {
    if list.department_id(name) != department {
        article_mut(list, name).department = Some(department.to_owned());
    }
}

pub fn forget_article(list: &mut ShoppingList, name: &str) {
    let key = article_key(name);
    list.articles.retain(|a| article_key(&a.name) != key);
}

/// The shopping is done: clears the cart and remembers what was bought.
pub fn finish_shopping(list: &mut ShoppingList) {
    for group in crate::view::groups(list, true) {
        article_mut(list, &group.name).bought += 1;
    }
    list.items.retain(|i| !i.done);
    // Far beyond what a household buys; the rarest go first.
    if list.articles.len() > MAX_ARTICLES {
        list.articles.sort_by_key(|a| std::cmp::Reverse((a.department.is_some(), a.bought)));
        list.articles.truncate(MAX_ARTICLES);
    }
}

pub fn add_department(list: &mut ShoppingList, name: &str, id: String) {
    let name = shortened(name, MAX_NAME_LENGTH);
    if name.is_empty() {
        return;
    }
    // «Sonstiges» stays last if it is.
    let last = list.departments.last().is_some_and(|d| d.id == OTHER);
    let at = list.departments.len() - usize::from(last);
    list.departments.insert(at, Department { id, name });
}

pub fn rename_department(list: &mut ShoppingList, id: &str, name: &str) {
    if let Some(department) = list.departments.iter_mut().find(|d| d.id == id) {
        department.name = name.to_owned();
    }
}

/// Moves a department one place up (-1) or down (1).
pub fn move_department(list: &mut ShoppingList, id: &str, by: isize) {
    let Some(from) = list.departments.iter().position(|d| d.id == id) else { return };
    if let Some(to) = from.checked_add_signed(by).filter(|to| *to < list.departments.len()) {
        list.departments.swap(from, to);
    }
}

/// Removes a department; its articles go where the catalog has them, or to «Sonstiges», which stays.
pub fn remove_department(list: &mut ShoppingList, id: &str) {
    if id == OTHER {
        return;
    }
    list.departments.retain(|d| d.id != id);
    for article in &mut list.articles {
        if article.department.as_deref() == Some(id) {
            article.department = None;
        }
    }
    list.articles.retain(|a| a.bought > 0 || a.department.is_some());
}
