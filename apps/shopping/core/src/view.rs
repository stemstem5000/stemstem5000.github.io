//! The list as it is shown: the same article as one line, by department, and the suggestions.

use std::collections::HashSet;

use crate::catalog::{self, article_key, department_of};
use crate::edits::joined_notes;
use crate::model::{Article, Department, Item, OTHER, Origin, ShoppingList};
use crate::quantity::{Quantity, sum_quantities};

impl Item {
    pub fn key(&self) -> String {
        article_key(&self.name)
    }

    pub fn quantity(&self) -> Quantity {
        Quantity { amount: self.amount, unit: self.unit.clone() }
    }
}

/// One line of the list: all items of an article that are still open, or all that are in the cart.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Group {
    pub key: String,
    pub name: String,
    /// All quantities together, as text; empty if none was given.
    pub quantity: String,
    pub done: bool,
    /// The remarks on it.
    pub note: String,
    /// The dishes it is for; empty for what somebody typed.
    pub origins: Vec<Origin>,
}

impl ShoppingList {
    pub fn article(&self, name: &str) -> Option<&Article> {
        let key = article_key(name);
        self.articles.iter().find(|a| article_key(&a.name) == key)
    }

    /// The department an article is shown in: the one chosen for it, else the catalog's, else «Sonstiges».
    pub fn department_id(&self, name: &str) -> &str {
        let existing = |id: &str| self.departments.iter().find(|d| d.id == id).map(|d| d.id.as_str());
        self.article(name)
            .and_then(|a| a.department.as_deref())
            .and_then(existing)
            .or_else(|| department_of(name).and_then(existing))
            .unwrap_or(OTHER)
    }

    /// Whether it is always in the house: as chosen, else as in the catalog.
    /// «frischer Pfeffer» is Pfeffer, but «Thon in Öl» is no oil.
    pub fn is_staple(&self, name: &str) -> bool {
        let words: Vec<&str> = name.split_whitespace().collect();
        let plain = match words.split_last() {
            Some((last, before)) if before.iter().all(|w| w.starts_with(char::is_lowercase)) => last,
            _ => name,
        };
        let chosen = |name: &str| self.article(name).and_then(|a| a.staple);
        chosen(name).or_else(|| chosen(plain)).unwrap_or_else(|| {
            let key = article_key(plain);
            catalog::STAPLES.iter().any(|s| article_key(s) == key)
        })
    }

    /// Everything that is always in the house, by name.
    pub fn staples(&self) -> Vec<String> {
        let chosen = self.articles.iter().filter(|a| a.staple == Some(true)).map(|a| a.name.clone());
        let mut names: Vec<String> =
            catalog::STAPLES.iter().filter(|s| self.is_staple(s)).map(|s| (*s).to_owned()).collect();
        for name in chosen {
            if !names.iter().any(|n| article_key(n) == article_key(&name)) {
                names.push(name);
            }
        }
        names.sort_by_key(|n| n.to_lowercase());
        names
    }

    /// Whether it is on the list, open or in the cart.
    pub fn has(&self, name: &str) -> bool {
        let key = article_key(name);
        self.items.iter().any(|i| i.key() == key)
    }

    pub fn is_open(&self, name: &str) -> bool {
        let key = article_key(name);
        self.items.iter().any(|i| !i.done && i.key() == key)
    }
}

/// The lines that are open (or in the cart), in the order they were added.
pub fn groups(list: &ShoppingList, done: bool) -> Vec<Group> {
    let mut found: Vec<(Group, Vec<Quantity>)> = vec![];
    let note = |key: &str| joined_notes(list.items.iter().filter(|i| i.done == done && i.key() == key));
    for item in list.items.iter().filter(|i| i.done == done) {
        let key = item.key();
        match found.iter_mut().find(|(group, _)| group.key == key) {
            Some((group, quantities)) => {
                quantities.push(item.quantity());
                group.origins.extend(item.origin.clone());
            }
            None => {
                let origins = item.origin.iter().cloned().collect();
                let (name, note) = (item.name.clone(), note(&key));
                let group = Group { key, name, quantity: String::new(), done, note, origins };
                found.push((group, vec![item.quantity()]));
            }
        }
    }
    found.into_iter().map(|(group, quantities)| Group { quantity: sum_quantities(&quantities), ..group }).collect()
}

/// The departments as they are passed in this shop; without one (or if it is gone) in the usual order.
pub fn departments_in(list: &ShoppingList, shop: Option<&str>) -> Vec<Department> {
    let Some(shop) = shop.and_then(|id| list.shops.iter().find(|s| s.id == id)) else {
        return list.departments.clone();
    };
    let mut ordered: Vec<Department> =
        shop.order.iter().filter_map(|id| list.departments.iter().find(|d| d.id == *id).cloned()).collect();
    // One the shop does not know yet comes after the one it usually follows.
    for (i, department) in list.departments.iter().enumerate() {
        if !ordered.iter().any(|d| d.id == department.id) {
            let before = i.checked_sub(1).map(|i| &list.departments[i].id);
            let at = before.and_then(|id| ordered.iter().position(|d| d.id == *id)).map_or(0, |at| at + 1);
            ordered.insert(at, department.clone());
        }
    }
    ordered
}

/// The open lines by department, in the order of the shop; empty departments are left out.
pub fn open_by_department(list: &ShoppingList, shop: Option<&str>) -> Vec<(Department, Vec<Group>)> {
    let open: Vec<(String, Group)> =
        groups(list, false).into_iter().map(|g| (list.department_id(&g.name).to_owned(), g)).collect();
    departments_in(list, shop)
        .into_iter()
        .map(|d| {
            let groups: Vec<_> = open.iter().filter(|(id, _)| *id == d.id).map(|(_, g)| g.clone()).collect();
            (d, groups)
        })
        .filter(|(_, groups)| !groups.is_empty())
        .collect()
}

/// Articles that fit the start of what was typed, those bought most often
/// first; not what is on the list already.
pub fn suggest(list: &ShoppingList, typed: &str, limit: usize) -> Vec<String> {
    let typed = typed.trim().to_lowercase();
    if typed.is_empty() {
        return vec![];
    }
    let mut seen: HashSet<String> = list.items.iter().filter(|i| !i.done).map(Item::key).collect();
    let known = list.articles.iter().map(|a| (a.name.as_str(), a.bought));
    let mut found: Vec<(bool, u32, String)> = vec![];
    for (name, bought) in known.chain(catalog::names().map(|n| (n, 0))) {
        let lower = name.to_lowercase();
        let at_start = lower.starts_with(&typed);
        let fits = at_start || lower.split([' ', '-']).any(|word| word.starts_with(&typed));
        if fits && seen.insert(article_key(name)) {
            found.push((at_start, bought, name.to_owned()));
        }
    }
    // Stable: what is equal stays in the order above.
    found.sort_by_key(|(at_start, bought, _)| (std::cmp::Reverse(*bought), !*at_start));
    found.into_iter().take(limit).map(|(.., name)| name).collect()
}

/// What is bought again and again and is not on the list, to add with one tap.
pub fn frequent(list: &ShoppingList, limit: usize) -> Vec<String> {
    let on_list: HashSet<String> = list.items.iter().map(Item::key).collect();
    let mut found: Vec<&Article> =
        list.articles.iter().filter(|a| a.bought >= 2 && !on_list.contains(&article_key(&a.name))).collect();
    found.sort_by_key(|a| std::cmp::Reverse(a.bought));
    found.into_iter().take(limit).map(|a| a.name.clone()).collect()
}
