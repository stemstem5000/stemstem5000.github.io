//! Combines two people's changes to the same budget (three-way merge), for
//! budgets shared by several devices. `base` is the state both started from.
//! Per income, category and position: what only one side changed is taken
//! from that side; if both changed the same field, `mine` wins. Incomes,
//! reserved incomes and positions are merged field by field (one person renames, the other changes
//! the amount: both stay), a category field by field and its positions one by one.
//!
//! New entries get the next free id (`category-4`), so two devices adding one
//! at the same time pick the same id. Before merging, my new entries whose id
//! the other side used for something else get a fresh id: both are kept.

use spaces_core::merge::{merge_keyed, pick, pick_fields};

use crate::budget::{Budget, Category};
use crate::edits::next_id;

fn merge_category(base: Option<&Category>, mine: Option<&Category>, theirs: Option<&Category>) -> Option<Category> {
    let (Some(b), Some(m), Some(t)) = (base, mine, theirs) else { return pick(base, mine, theirs) };
    let name = if m.name == b.name { &t.name } else { &m.name };
    let amount = if m.amount.to_bits() == b.amount.to_bits() { t.amount } else { m.amount };
    Some(Category {
        id: m.id.clone(),
        name: name.clone(),
        amount,
        items: merge_keyed(&b.items, &m.items, &t.items, |i| i.id.clone(), pick_fields),
    })
}

/// `mine` with fresh ids for its new entries whose id `theirs` uses for another new entry.
fn separate_new_ids(base: &Budget, mine: &Budget, theirs: &Budget) -> Budget {
    let mut used = Budget {
        incomes: [&base.incomes[..], &mine.incomes, &theirs.incomes].concat(),
        categories: [&base.categories[..], &mine.categories, &theirs.categories].concat(),
        reserved: [&base.reserved[..], &mine.reserved, &theirs.reserved].concat(),
    };
    let prefix = |id: &str| id.rsplit_once('-').map_or(id, |(p, _)| p).to_owned();
    let mut fresh = |id: &str| {
        let id = next_id(&used, &prefix(id));
        // Reserve it, so the next fresh id differs.
        used.incomes.push(crate::budget::Income { id: id.clone(), name: String::new(), amount: 0.0 });
        id
    };

    let mut result = mine.clone();
    for income in &mut result.incomes {
        let clash = theirs.incomes.iter().find(|t| t.id == income.id);
        if !base.incomes.iter().any(|b| b.id == income.id) && clash.is_some_and(|t| t != income) {
            income.id = fresh(&income.id);
        }
    }
    for reserved in &mut result.reserved {
        let clash = theirs.reserved.iter().find(|t| t.id == reserved.id);
        if !base.reserved.iter().any(|b| b.id == reserved.id) && clash.is_some_and(|t| t != reserved) {
            reserved.id = fresh(&reserved.id);
        }
    }
    for category in &mut result.categories {
        let in_base = base.categories.iter().find(|b| b.id == category.id);
        let in_theirs = theirs.categories.iter().find(|t| t.id == category.id);
        if in_base.is_none() && in_theirs.is_some_and(|t| t != category) {
            category.id = fresh(&category.id);
            continue; // a category of its own: its positions cannot clash
        }
        let (Some(b), Some(t)) = (in_base, in_theirs) else { continue };
        for item in &mut category.items {
            let clash = t.items.iter().find(|i| i.id == item.id);
            if !b.items.iter().any(|i| i.id == item.id) && clash.is_some_and(|i| i != item) {
                item.id = fresh(&item.id);
            }
        }
    }
    result
}

pub fn merge_budgets(base: &Budget, mine: &Budget, theirs: &Budget) -> Budget {
    let mine = &separate_new_ids(base, mine, theirs);
    Budget {
        incomes: merge_keyed(&base.incomes, &mine.incomes, &theirs.incomes, |i| i.id.clone(), pick_fields),
        categories: merge_keyed(
            &base.categories,
            &mine.categories,
            &theirs.categories,
            |c| c.id.clone(),
            merge_category,
        ),
        reserved: merge_keyed(&base.reserved, &mine.reserved, &theirs.reserved, |r| r.id.clone(), pick_fields),
    }
}
