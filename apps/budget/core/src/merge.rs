//! Combines two people's changes to the same budget (three-way merge), for
//! budgets shared by several devices. `base` is the state both started from.
//! Per income, category and position: what only one side changed is taken
//! from that side; if both changed the same field, `mine` wins. Incomes,
//! reserved incomes and positions are merged field by field (one person renames, the other changes
//! the amount: both stay), a category field by field and its positions one by one.
//!
//! New entries have random ids. Until December 2026 they were counted
//! (`category-4`), so two devices adding one at the same time picked the same
//! id. For those my new entries whose id the other side used for something else
//! get the next free number before merging: both are kept.

use std::collections::HashMap;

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
pub(crate) fn separate_new_ids(base: &Budget, mine: &Budget, theirs: &Budget) -> Budget {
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

    // Ids are unique in the whole budget, so the same one elsewhere clashes, too.
    let mut elsewhere: HashMap<&str, String> = HashMap::new();
    elsewhere.extend(theirs.incomes.iter().map(|i| (i.id.as_str(), "income".to_owned())));
    elsewhere.extend(theirs.reserved.iter().map(|r| (r.id.as_str(), "reserved".to_owned())));
    for category in &theirs.categories {
        elsewhere.insert(&category.id, "category".to_owned());
        elsewhere.extend(category.items.iter().map(|i| (i.id.as_str(), format!("item of {}", category.id))));
    }
    let is_elsewhere = |id: &str, place: &str| elsewhere.get(id).is_some_and(|p| p != place);

    let mut result = mine.clone();
    for income in &mut result.incomes {
        let differs = theirs.incomes.iter().any(|t| t.id == income.id && t != income);
        let is_new = !base.incomes.iter().any(|b| b.id == income.id);
        if is_new && (differs || is_elsewhere(&income.id, "income")) {
            income.id = fresh(&income.id);
        }
    }
    for reserved in &mut result.reserved {
        let differs = theirs.reserved.iter().any(|t| t.id == reserved.id && t != reserved);
        let is_new = !base.reserved.iter().any(|b| b.id == reserved.id);
        if is_new && (differs || is_elsewhere(&reserved.id, "reserved")) {
            reserved.id = fresh(&reserved.id);
        }
    }
    for category in &mut result.categories {
        let in_base = base.categories.iter().find(|b| b.id == category.id);
        let in_theirs = theirs.categories.iter().find(|t| t.id == category.id);
        if in_base.is_none() && (in_theirs.is_some_and(|t| t != category) || is_elsewhere(&category.id, "category")) {
            category.id = fresh(&category.id);
        }
        let place = format!("item of {}", category.id);
        for item in &mut category.items {
            let differs = in_theirs.is_some_and(|t| t.items.iter().any(|i| i.id == item.id && i != item));
            let is_new = !in_base.is_some_and(|b| b.items.iter().any(|i| i.id == item.id));
            if is_new && (differs || is_elsewhere(&item.id, &place)) {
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
