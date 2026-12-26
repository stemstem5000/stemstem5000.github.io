//! Combines two people's changes to the same plan (three-way merge).
//! `base` is the state both started from. What only one side changed is taken
//! from that side; if both changed the same thing, `mine` wins. Meals and
//! slots are merged field by field (one person edits the ingredients, the
//! other the photo: both stay), the weekday rules per slot, the plan per day
//! and slot. References that no longer exist afterwards (e.g. an entry for a
//! meal the other person removed) are dropped.
//!
//! New meals and slots have random ids. Until December 2026 they were counted
//! (`meal-7`), so two devices adding one at the same time picked the same id.
//! For those my new ones whose id the other side used for something else get
//! the next free number before merging: both are kept.

use std::collections::{HashMap, HashSet};

use spaces_core::merge::{merge_keyed, pick, pick_fields};

use crate::edits::sort_entries;
use crate::model::{EntryKind, MealPlan, PlanEntry, Settings, SlotRule};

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

/// `mine` with fresh ids for its new meals and slots whose id `theirs` uses
/// for something else, and every reference to them changed along.
pub(crate) fn separate_new_ids(base: &MealPlan, mine: &MealPlan, theirs: &MealPlan) -> MealPlan {
    let ids = |plan: &MealPlan| -> Vec<String> {
        plan.meals.iter().map(|m| m.id.clone()).chain(plan.settings.slots.iter().map(|s| s.id.clone())).collect()
    };
    let mut used: HashSet<String> = [ids(base), ids(mine), ids(theirs)].concat().into_iter().collect();
    let mut fresh = |id: &str| {
        let prefix = id.rsplit_once('-').map_or(id, |(p, _)| p);
        let id = (1..).map(|n| format!("{prefix}-{n}")).find(|id| !used.contains(id)).expect("endless ids");
        used.insert(id.clone());
        id
    };

    let mut result = mine.clone();
    let mut meals = HashMap::new();
    for meal in &mut result.meals {
        let clash = theirs.meal(&meal.id);
        if base.meal(&meal.id).is_none() && clash.is_some_and(|t| t != meal) {
            let id = fresh(&meal.id);
            meals.insert(std::mem::replace(&mut meal.id, id.clone()), id);
        }
    }
    let mut slots = HashMap::new();
    let slot = |plan: &MealPlan, id: &str| plan.settings.slots.iter().find(|s| s.id == id).cloned();
    for s in &mut result.settings.slots {
        if slot(base, &s.id).is_none() && slot(theirs, &s.id).is_some_and(|t| t != *s) {
            let id = fresh(&s.id);
            slots.insert(std::mem::replace(&mut s.id, id.clone()), id);
        }
    }

    let renamed = |map: &HashMap<String, String>, id: &mut String| {
        if let Some(new) = map.get(id) {
            id.clone_from(new);
        }
    };
    for meal in &mut result.meals {
        meal.slot_ids.iter_mut().for_each(|id| renamed(&slots, id));
    }
    for rules in &mut result.settings.week {
        rules.iter_mut().for_each(|r| renamed(&slots, &mut r.slot_id));
    }
    for entry in &mut result.entries {
        renamed(&slots, &mut entry.slot_id);
        if let Some(id) = &mut entry.meal_id {
            renamed(&meals, id);
        }
    }
    result
}

fn merge_settings(base: &Settings, mine: &Settings, theirs: &Settings) -> Settings {
    let slots = merge_keyed(&base.slots, &mine.slots, &theirs.slots, |s| s.id.clone(), pick_fields);
    let order: HashMap<&str, usize> = slots.iter().enumerate().map(|(i, s)| (s.id.as_str(), i)).collect();
    let empty = Vec::new();
    let day = |week: &[Vec<SlotRule>], i: usize| week.get(i).cloned().unwrap_or_else(|| empty.clone());
    let week = (0..mine.week.len().max(theirs.week.len()))
        .map(|i| {
            let (b, m, t) = (day(&base.week, i), day(&mine.week, i), day(&theirs.week, i));
            let mut rules = merge_keyed(&b, &m, &t, |r| r.slot_id.clone(), pick);
            rules.sort_by_key(|r| order.get(r.slot_id.as_str()).copied().unwrap_or(usize::MAX));
            rules
        })
        .collect();
    let number = |f: fn(&Settings) -> i64| pick(Some(&f(base)), Some(&f(mine)), Some(&f(theirs))).unwrap_or(f(mine));
    Settings { slots, week, horizon_days: number(|s| s.horizon_days), min_repeat_days: number(|s| s.min_repeat_days) }
}

pub fn merge_plans(base: &MealPlan, mine: &MealPlan, theirs: &MealPlan) -> MealPlan {
    let mine = &separate_new_ids(base, mine, theirs);
    let mut merged = MealPlan {
        meals: merge_keyed(&base.meals, &mine.meals, &theirs.meals, |m| m.id.clone(), pick_fields),
        settings: merge_settings(&base.settings, &mine.settings, &theirs.settings),
        entries: merge_keyed(&base.entries, &mine.entries, &theirs.entries, entry_key, pick),
    };
    remove_dangling_references(&mut merged);
    let settings = merged.settings.clone();
    sort_entries(&settings, &mut merged.entries);
    merged
}
