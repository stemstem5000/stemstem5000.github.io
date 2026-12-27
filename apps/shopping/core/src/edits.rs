//! Edit operations on a shopping list.

use spaces_core::lang::tr;

use crate::catalog::article_key;
use crate::model::{Article, Department, Item, OTHER, Shop, ShoppingList};
use crate::quantity::{parse_entry, parse_quantity};
use crate::validation::{MAX_ARTICLES, MAX_NAME_LENGTH, MAX_NOTE_LENGTH, MAX_UNIT_LENGTH};
use crate::view::departments_in;

pub(crate) fn shortened(text: &str, max: usize) -> String {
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
        list.items.push(Item {
            id: new_id(),
            name,
            amount: quantity.amount,
            unit: quantity.unit,
            done: false,
            note: String::new(),
            origin: None,
        });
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

/// The remarks of several items as one text, each only once.
pub(crate) fn joined_notes<'a>(items: impl Iterator<Item = &'a Item>) -> String {
    let mut notes: Vec<&str> = vec![];
    for note in items.map(|i| i.note.as_str()).filter(|n| !n.is_empty()) {
        if !notes.contains(&note) {
            notes.push(note);
        }
    }
    notes.join(" · ")
}

/// Sets the remark of a line; empty takes it away.
pub fn set_note(list: &mut ShoppingList, key: &str, done: bool, note: &str) {
    let mut note = shortened(note, MAX_NOTE_LENGTH);
    for item in list.items.iter_mut().filter(|i| i.done == done && i.key() == key) {
        // On the first item, so it is there once.
        item.note = std::mem::take(&mut note);
    }
}

/// Changes a line. A new quantity stands for all of its items, so they become one.
pub fn edit_group(list: &mut ShoppingList, key: &str, done: bool, name: &str, quantity: Option<&str>) {
    let name = shortened(name, MAX_NAME_LENGTH);
    let in_group = |i: &Item| i.done == done && i.key() == key;
    let Some(first) = list.items.iter().find(|i| in_group(i)).map(|i| i.id.clone()) else { return };
    if quantity.is_some() {
        // The new quantity is no longer the one of a single dish.
        let several = list.items.iter().filter(|i| in_group(i)).count() > 1;
        let note = joined_notes(list.items.iter().filter(|i| in_group(i)));
        if several && let Some(item) = list.items.iter_mut().find(|i| i.id == first) {
            item.origin = None;
            item.note = shortened(&note, MAX_NOTE_LENGTH);
        }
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

pub(crate) fn article_mut<'a>(list: &'a mut ShoppingList, name: &str) -> &'a mut Article {
    let key = article_key(name);
    let index = list.articles.iter().position(|a| article_key(&a.name) == key).unwrap_or_else(|| {
        list.articles.push(Article { name: name.trim().to_owned(), ..Article::default() });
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

/// Whether an article is always in the house, from now on.
pub fn set_staple(list: &mut ShoppingList, name: &str, staple: bool) {
    if list.is_staple(name) != staple {
        article_mut(list, name).staple = Some(staple);
    }
}

pub fn forget_article(list: &mut ShoppingList, name: &str) {
    let key = article_key(name);
    list.articles.retain(|a| article_key(&a.name) != key);
}

/// The shopping is done: clears the cart and remembers what was bought today.
pub fn finish_shopping(list: &mut ShoppingList, today: &str) {
    for group in crate::view::groups(list, true) {
        article_mut(list, &group.name).bought_on(today);
    }
    list.items.retain(|i| !i.done);
    // Far beyond what a household buys; the rarest go first.
    if list.articles.len() > MAX_ARTICLES {
        list.articles.sort_by_key(|a| std::cmp::Reverse((a.is_chosen(), a.bought)));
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

/// Moves a department by some places, up if negative; the ones between make room: in this shop, or in the usual order.
pub fn move_department(list: &mut ShoppingList, shop: Option<&str>, id: &str, by: isize) {
    let mut order: Vec<String> = departments_in(list, shop).into_iter().map(|d| d.id).collect();
    let Some(from) = order.iter().position(|d| d == id) else { return };
    let Some(to) = from.checked_add_signed(by).filter(|to| *to < order.len()) else { return };
    let moved = order.remove(from);
    order.insert(to, moved);
    match shop.and_then(|shop| list.shops.iter_mut().find(|s| s.id == shop)) {
        Some(shop) => shop.order = order,
        None => {
            let moved = list.departments.remove(from);
            list.departments.insert(to, moved);
        }
    }
}

/// Supermarkets and the like, by the start of a word: a new shop with such a name has everything.
const SUPERMARKETS: [&str; 16] = [
    "coop",
    "migros",
    "aldi",
    "lidl",
    "denner",
    "volg",
    "spar",
    "landi",
    "manor",
    "globus",
    "edeka",
    "rewe",
    "kaufland",
    "supermarkt",
    "alnatura",
    "dorfladen",
];

/// Common shops, to add with one tap.
const COMMON_SHOPS: [(&str, &str); 12] = [
    ("Migros", "Migros"),
    ("Coop", "Coop"),
    ("Apotheke", "Pharmacy"),
    ("Bäckerei", "Bakery"),
    ("Metzgerei", "Butcher"),
    ("Drogerie", "Drugstore"),
    ("Baumarkt", "DIY store"),
    ("Getränkemarkt", "Drinks store"),
    ("Käserei", "Cheese shop"),
    ("Wochenmarkt", "Market"),
    ("Gärtnerei", "Garden centre"),
    ("Tierhandlung", "Pet shop"),
];

/// The common shops the list does not have yet; «Coop Bahnhof» is a Coop.
pub fn suggested_shops(list: &ShoppingList) -> Vec<&'static str> {
    let has = |name: &str| list.shops.iter().any(|s| s.name.to_lowercase().starts_with(&name.to_lowercase()));
    COMMON_SHOPS
        .into_iter()
        .filter(|(german, english)| !has(german) && !has(english))
        .map(|(german, english)| tr(german, english))
        .collect()
}

fn is_supermarket(name: &str) -> bool {
    let name = name.to_lowercase();
    name.split_whitespace().any(|word| SUPERMARKETS.iter().any(|s| word.starts_with(s)))
}

/// Adds a shop; it starts with the usual order.
pub fn add_shop(list: &mut ShoppingList, name: &str, id: String) {
    let name = shortened(name, MAX_NAME_LENGTH);
    if !name.is_empty() {
        let order = list.departments.iter().map(|d| d.id.clone()).collect();
        list.shops.push(Shop { special: !is_supermarket(&name), id, name, order });
    }
}

pub fn rename_shop(list: &mut ShoppingList, id: &str, name: &str) {
    if let Some(shop) = list.shops.iter_mut().find(|s| s.id == id) {
        shop.name = name.to_owned();
    }
}

/// Whether a shop has only what is assigned to it.
pub fn set_special(list: &mut ShoppingList, id: &str, special: bool) {
    if let Some(shop) = list.shops.iter_mut().find(|s| s.id == id) {
        shop.special = special;
    }
}

/// Removes a shop; its articles are bought with everything else again.
pub fn remove_shop(list: &mut ShoppingList, id: &str) {
    list.shops.retain(|s| s.id != id);
    for article in &mut list.articles {
        if article.shop.as_deref() == Some(id) {
            article.shop = None;
        }
    }
    list.articles.retain(Article::says_something);
}

/// Where an article is bought, from now on; None for no shop in particular.
pub fn set_shop(list: &mut ShoppingList, name: &str, shop: Option<&str>) {
    if list.shop_of(name).map(|s| s.id.as_str()) != shop {
        article_mut(list, name).shop = shop.map(str::to_owned);
    }
}

/// Adds what was typed while a shop is chosen (see [`add_entries`]). In a
/// pharmacy or bakery it is meant for there, unless it has another shop.
pub fn add_entries_in(
    list: &mut ShoppingList,
    shop: Option<&str>,
    text: &str,
    new_id: impl FnMut() -> String,
) -> Vec<String> {
    let already = add_entries(list, text, new_id);
    if let Some(id) = shop.filter(|id| list.shops.iter().any(|s| s.id == *id && s.special)) {
        for name in entry_names(text) {
            if list.shop_of(&name).is_none() {
                set_shop(list, &name, Some(id));
            }
        }
    }
    already
}

/// The names of the articles in what was typed.
pub fn entry_names(text: &str) -> Vec<String> {
    split_entries(text).iter().map(|entry| shortened(&parse_entry(entry).1, MAX_NAME_LENGTH)).collect()
}

/// Removes a department; its articles go where the catalog has them, or to «Sonstiges», which stays.
pub fn remove_department(list: &mut ShoppingList, id: &str) {
    if id == OTHER {
        return;
    }
    list.departments.retain(|d| d.id != id);
    for shop in &mut list.shops {
        shop.order.retain(|d| d != id);
    }
    for article in &mut list.articles {
        if article.department.as_deref() == Some(id) {
            article.department = None;
        }
    }
    list.articles.retain(Article::says_something);
}
