//! What a meal's history says, and the suggestion that fills the open slots of the coming days.
//!
//! For every open slot (in date order) each fitting meal gets a score: the
//! distance in days to its nearest serving (past or planned) divided by its
//! target interval. A meal whose time has come scores about 1, an overdue one
//! more. Meals that were served too recently (within the minimum distance or
//! less than half their interval ago), need more effort than the day allows or
//! don't fit the slot are left out; if nothing is left, the slot stays open.
//! Sharing a tag with a meal on a neighbouring day lowers the score, a little
//! randomness keeps plans varied. The best score wins.

use std::collections::HashMap;

use crate::dates::{IsoDate, add_days, date_range, days_between, weekday_index};
use crate::edits::{SlotRef, sort_entries};
use crate::model::{Effort, EntryKind, Meal, MealPlan, PlanEntry, SlotRule};

/// Where a meal stands: when it was last eaten, when it is planned next and how overdue it is.
#[derive(Clone, Debug, PartialEq)]
pub struct MealStatus {
    pub meal_id: String,
    /// Last day before today it was eaten (from the plan or `lastCooked`).
    pub last_eaten: Option<IsoDate>,
    pub days_since: Option<i64>,
    /// Next planned day from today on.
    pub next_planned: Option<IsoDate>,
    /// Days since divided by the target interval: 1 means due now, above 1 overdue. None if never eaten.
    pub due_ratio: Option<f64>,
    /// Times eaten according to the plan, before today.
    pub times_eaten: usize,
}

impl MealStatus {
    /// Due and not planned yet.
    pub fn is_due(&self) -> bool {
        self.next_planned.is_none() && self.due_ratio.is_some_and(|r| r >= 1.0)
    }
}

fn entry_dates<'a>(entries: &'a [PlanEntry], meal: &'a Meal) -> impl Iterator<Item = &'a IsoDate> + 'a {
    entries.iter().filter(move |e| e.kind == EntryKind::Meal && e.meal_id.as_deref() == Some(&meal.id)).map(|e| &e.date)
}

/// Every day a meal appears in the entries, plus its `lastCooked` date.
pub fn meal_dates<'a>(entries: &'a [PlanEntry], meal: &'a Meal) -> Vec<&'a str> {
    entry_dates(entries, meal).map(String::as_str).chain(meal.last_cooked.as_deref()).collect()
}

pub fn meal_status(plan: &MealPlan, meal: &Meal, today: &str) -> MealStatus {
    let dates: Vec<&IsoDate> = entry_dates(&plan.entries, meal).collect();
    let past = dates
        .iter()
        .map(|d| d.as_str())
        .filter(|d| *d < today)
        .chain(meal.last_cooked.as_deref().filter(|d| *d < today));
    let last_eaten = past.max().map(str::to_owned);
    let next_planned = dates.iter().filter(|d| d.as_str() >= today).min().map(|d| (*d).clone());
    let days_since = last_eaten.as_deref().map(|d| days_between(d, today));
    MealStatus {
        meal_id: meal.id.clone(),
        due_ratio: days_since.map(|d| d as f64 / meal.frequency.days()),
        last_eaten,
        days_since,
        next_planned,
        times_eaten: dates.iter().filter(|d| d.as_str() < today).count(),
    }
}

pub fn meal_statuses(plan: &MealPlan, today: &str) -> HashMap<String, MealStatus> {
    plan.meals.iter().map(|m| (m.id.clone(), meal_status(plan, m, today))).collect()
}

/// Small, seedable random number generator (mulberry32, as in the TypeScript app).
pub struct Random(u32);

impl Random {
    pub fn new(seed: u32) -> Self {
        Self(seed)
    }

    /// A number in [0, 1).
    pub fn next_f64(&mut self) -> f64 {
        self.0 = self.0.wrapping_add(0x6d2b_79f5);
        let mut t = self.0;
        t = (t ^ (t >> 15)).wrapping_mul(t | 1);
        t ^= t.wrapping_add((t ^ (t >> 7)).wrapping_mul(t | 61));
        f64::from(t ^ (t >> 14)) / 4_294_967_296.0
    }
}

/// Score of a meal that was never eaten: a bit more than «due», so new meals get tried.
const NEVER_EATEN_SCORE: f64 = 1.25;
/// A meal is suggested again at the earliest after half its interval, so rare meals stay rare.
const MIN_SCORE: f64 = 0.5;
const TAG_PENALTY: f64 = 0.75;
const JITTER: f64 = 0.3;

/// The slots planned on a day: those of the weekday rule.
pub fn rules_for_date<'a>(plan: &'a MealPlan, date: &str) -> &'a [SlotRule] {
    plan.settings.week.get(weekday_index(date)).map_or(&[], Vec::as_slice)
}

#[derive(Clone, Debug)]
pub struct ScoredMeal<'a> {
    pub meal: &'a Meal,
    pub score: f64,
}

/// Meals that may go into a slot, best first, without randomness.
/// `entries` is the plan as it stands, without the slot itself. Not `strict`
/// also allows meals that are less than half their interval ago (still never
/// within the minimum distance), for when the user asks for an alternative.
pub fn rank_meals<'a>(
    plan: &'a MealPlan,
    entries: &[PlanEntry],
    date: &str,
    rule: &SlotRule,
    strict: bool,
) -> Vec<ScoredMeal<'a>> {
    let neighbour_tags: Vec<&str> = entries
        .iter()
        .filter(|e| e.kind == EntryKind::Meal && days_between(date, &e.date).abs() == 1)
        .filter_map(|e| plan.meals.iter().find(|m| Some(&m.id) == e.meal_id.as_ref()))
        .flat_map(|m| m.tags.iter().map(String::as_str))
        .collect();
    let min_distance = plan.settings.min_repeat_days.max(1);

    let mut ranked: Vec<ScoredMeal<'a>> = plan
        .meals
        .iter()
        .filter(|m| m.can_be_suggested())
        .filter(|m| m.slot_ids.is_empty() || m.slot_ids.contains(&rule.slot_id))
        .filter(|m| m.effort.rank() <= rule.max_effort.rank())
        .filter_map(|meal| {
            let distance = meal_dates(entries, meal).iter().map(|d| days_between(date, d).abs()).min();
            if distance.is_some_and(|d| d < min_distance) {
                return None;
            }
            let base = distance.map_or(NEVER_EATEN_SCORE, |d| d as f64 / meal.frequency.days());
            if strict && base < MIN_SCORE {
                return None;
            }
            let shared = meal.tags.iter().filter(|t| neighbour_tags.contains(&t.as_str())).count();
            Some(ScoredMeal { meal, score: base * TAG_PENALTY.powi(shared as i32) })
        })
        .collect();
    // Stable, like Array.prototype.sort.
    ranked.sort_by(|a, b| b.score.partial_cmp(&a.score).unwrap_or(std::cmp::Ordering::Equal));
    ranked
}

fn pick<'a>(ranked: &[ScoredMeal<'a>], random: &mut Random) -> Option<&'a Meal> {
    let mut best: Option<ScoredMeal<'a>> = None;
    for candidate in ranked {
        let score = candidate.score * (1.0 - JITTER / 2.0 + JITTER * random.next_f64());
        if best.as_ref().is_none_or(|b| score > b.score) {
            best = Some(ScoredMeal { meal: candidate.meal, score });
        }
    }
    best.map(|b| b.meal)
}

/// The dates the plan shows from today on.
pub fn plan_dates(plan: &MealPlan, today: &str) -> Vec<IsoDate> {
    date_range(today, plan.settings.horizon_days)
}

/// Suggests meals for every slot from today to the end of the horizon that is
/// empty or holds an earlier, unpinned suggestion. Pinned entries, eating out,
/// leftovers and the past are kept.
pub fn suggest_plan(plan: &MealPlan, today: &str, seed: u32) -> MealPlan {
    let mut random = Random::new(seed);
    let end = add_days(today, plan.settings.horizon_days);
    let replaceable =
        |e: &PlanEntry| e.date.as_str() >= today && e.date < end && e.kind == EntryKind::Meal && !e.pinned;
    let mut entries: Vec<PlanEntry> = plan.entries.iter().filter(|e| !replaceable(e)).cloned().collect();

    for date in plan_dates(plan, today) {
        for rule in rules_for_date(plan, &date) {
            if entries.iter().any(|e| e.date == date && e.slot_id == rule.slot_id) {
                continue;
            }
            let chosen = pick(&rank_meals(plan, &entries, &date, rule, true), &mut random).map(|m| m.id.clone());
            if let Some(meal_id) = chosen {
                entries.push(PlanEntry {
                    date: date.clone(),
                    slot_id: rule.slot_id.clone(),
                    kind: EntryKind::Meal,
                    meal_id: Some(meal_id),
                    pinned: false,
                });
            }
        }
    }
    sort_entries(&plan.settings, &mut entries);
    MealPlan { entries, ..plan.clone() }
}

/// Suggests a different meal for one slot. The new choice stays a suggestion
/// (unpinned). If no meal is due, one that is not quite due yet is taken.
/// None if nothing else fits.
pub fn reroll_slot(plan: &MealPlan, slot: &SlotRef, seed: u32) -> Option<MealPlan> {
    let current = plan.entries.iter().find(|e| e.date == slot.date && e.slot_id == slot.slot_id);
    let current_meal = current.and_then(|e| e.meal_id.clone());
    let entries: Vec<PlanEntry> =
        plan.entries.iter().filter(|e| !(e.date == slot.date && e.slot_id == slot.slot_id)).cloned().collect();
    let fallback = SlotRule { slot_id: slot.slot_id.clone(), max_effort: Effort::Elaborate };
    let rule = rules_for_date(plan, &slot.date).iter().find(|r| r.slot_id == slot.slot_id).unwrap_or(&fallback);
    let others = |strict: bool| -> Vec<ScoredMeal<'_>> {
        rank_meals(plan, &entries, &slot.date, rule, strict)
            .into_iter()
            .filter(|s| Some(&s.meal.id) != current_meal.as_ref())
            .collect()
    };
    let strict = others(true);
    let ranked = if strict.is_empty() { others(false) } else { strict };
    let meal = pick(&ranked, &mut Random::new(seed))?;
    let mut next = MealPlan { entries: entries.clone(), ..plan.clone() };
    next.entries.push(PlanEntry {
        date: slot.date.clone(),
        slot_id: slot.slot_id.clone(),
        kind: EntryKind::Meal,
        meal_id: Some(meal.id.clone()),
        pinned: false,
    });
    sort_entries(&plan.settings, &mut next.entries);
    Some(next)
}
