//! Combines two people's changes to the same plan (three-way merge).
//! `base` is the state both started from. Per meal, per plan slot and for the
//! settings: what only one side changed is taken from that side; if both
//! changed the same thing, `mine` wins. References that no longer exist
//! afterwards (e.g. an entry for a meal the other person removed) are dropped.

use std::collections::{HashMap, HashSet};

use crate::edits::sort_entries;
use crate::model::{EntryKind, MealPlan, PlanEntry};

fn pick<T: PartialEq + Clone>(base: Option<&T>, mine: Option<&T>, theirs: Option<&T>) -> Option<T> {
    if mine == base { theirs.cloned() } else { mine.cloned() }
}

fn merge_keyed<T: PartialEq + Clone>(base: &[T], mine: &[T], theirs: &[T], key: impl Fn(&T) -> String) -> Vec<T> {
    let by_key = |list: &[T]| list.iter().map(|item| (key(item), item.clone())).collect::<HashMap<_, _>>();
    let (b, m, t) = (by_key(base), by_key(mine), by_key(theirs));
    // Their order first, then what only exists on my side, in my order.
    let mut seen = HashSet::new();
    theirs
        .iter()
        .chain(mine)
        .map(&key)
        .filter(|k| seen.insert(k.clone()))
        .filter_map(|k| pick(b.get(&k), m.get(&k), t.get(&k)))
        .collect()
}

fn entry_key(e: &PlanEntry) -> String {
    format!("{}|{}", e.date, e.slot_id)
}

/// Drops anything that points to a meal or slot that does not exist.
pub fn remove_dangling_references(plan: &mut MealPlan) {
    let slot_ids: HashSet<String> = plan.settings.slots.iter().map(|s| s.id.clone()).collect();
    let meal_ids: HashSet<String> = plan.meals.iter().map(|m| m.id.clone()).collect();
    for meal in &mut plan.meals {
        meal.slot_ids.retain(|id| slot_ids.contains(id));
    }
    for rules in &mut plan.settings.week {
        rules.retain(|r| slot_ids.contains(&r.slot_id));
    }
    let mut seen = HashSet::new();
    plan.entries.retain(|e| {
        let points_somewhere = slot_ids.contains(&e.slot_id)
            && (e.kind != EntryKind::Meal || e.meal_id.as_ref().is_some_and(|id| meal_ids.contains(id)));
        seen.insert(entry_key(e)) && points_somewhere
    });
}

pub fn merge_plans(base: &MealPlan, mine: &MealPlan, theirs: &MealPlan) -> MealPlan {
    let mut merged = MealPlan {
        meals: merge_keyed(&base.meals, &mine.meals, &theirs.meals, |m| m.id.clone()),
        settings: pick(Some(&base.settings), Some(&mine.settings), Some(&theirs.settings))
            .unwrap_or_else(|| mine.settings.clone()),
        entries: merge_keyed(&base.entries, &mine.entries, &theirs.entries, entry_key),
    };
    remove_dangling_references(&mut merged);
    let settings = merged.settings.clone();
    sort_entries(&settings, &mut merged.entries);
    merged
}
