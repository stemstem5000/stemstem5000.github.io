//! Taking ingredients over to the list: first everything the chosen dishes
//! need, as an overview to deselect what is there, then the rest as items.

use std::collections::HashSet;

use crate::dishes::Dish;
use crate::edits::shortened;
use crate::ingredients::{ingredient_key, read_ingredients};
use crate::model::{Item, Origin, ShoppingList, Taken};
use crate::quantity::{Quantity, sum_quantities};
use crate::validation::MAX_LINE_LENGTH;

/// One article the chosen dishes need, all quantities together.
#[derive(Clone, Debug, PartialEq)]
pub struct Need {
    pub key: String,
    pub name: String,
    pub quantity: String,
    /// Always in the house: deselected at first.
    pub staple: bool,
    /// Open on the list already; the new quantity comes on top.
    pub on_list: bool,
    /// What becomes an item each: they stay apart per dish.
    pub parts: Vec<(Quantity, Origin)>,
}

/// What these dishes need, each `factor` times.
pub fn needs(list: &ShoppingList, dishes: &[(Dish, f64)]) -> Vec<Need> {
    let mut found: Vec<Need> = vec![];
    for (dish, factor) in dishes {
        for line in dish.lines() {
            let origin = Origin {
                dish: shortened(&dish.name, MAX_LINE_LENGTH),
                date: dish.planned.as_ref().map(|p| p.entry.date.clone()),
                // The line says what one time the recipe needs.
                line: if *factor == 1.0 {
                    shortened(&line, MAX_LINE_LENGTH)
                } else {
                    format!("{} ({factor}×)", shortened(&line, MAX_LINE_LENGTH - 10))
                },
            };
            for ingredient in read_ingredients(&line, *factor) {
                let key = ingredient_key(&ingredient);
                let part = (ingredient.quantity, origin.clone());
                match found.iter_mut().find(|n| n.key == key) {
                    Some(need) => need.parts.push(part),
                    None => found.push(Need {
                        key,
                        staple: list.is_staple(&ingredient.name),
                        on_list: list.is_open(&ingredient.name),
                        name: ingredient.name,
                        quantity: String::new(),
                        parts: vec![part],
                    }),
                }
            }
        }
    }
    for need in &mut found {
        need.quantity = sum_quantities(need.parts.iter().map(|(quantity, _)| quantity));
    }
    found
}

/// Puts the chosen articles on the list and remembers which planned dishes
/// were taken over; those before `today` are forgotten.
pub fn take_over(
    list: &mut ShoppingList,
    chosen: &[Need],
    dishes: &[(Dish, f64)],
    today: &str,
    mut new_id: impl FnMut() -> String,
) {
    for need in chosen {
        for (quantity, origin) in &need.parts {
            list.items.push(Item {
                id: new_id(),
                name: need.name.clone(),
                amount: quantity.amount,
                unit: quantity.unit.clone(),
                done: false,
                note: String::new(),
                origin: Some(origin.clone()),
            });
        }
    }
    list.taken.retain(|t| t.date.as_str() >= today);
    let known: HashSet<Taken> = list.taken.iter().cloned().collect();
    let new = dishes.iter().filter_map(|(dish, _)| dish.planned.as_ref()).map(|p| p.entry.clone());
    list.taken.extend(new.filter(|t| !known.contains(t)));
}

impl ShoppingList {
    /// Whether this planned dish was taken over already.
    pub fn is_taken(&self, dish: &Dish) -> bool {
        dish.planned.as_ref().is_some_and(|p| self.taken.contains(&p.entry))
    }
}
