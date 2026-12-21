//! Edit operations on a meal plan. Each takes the plan and returns the changed one.

use std::collections::{HashMap, HashSet};

use crate::dates::IsoDate;
use crate::model::{
    Effort, EntryKind, Frequency, Meal, MealPlan, MealSource, PlanEntry, Settings, SharedRecipe, Slot, SlotRule,
};

/// Default day: lunch and dinner, simple meals during the week, more time on weekends.
pub fn create_default_settings() -> Settings {
    let lunch = "slot-1";
    let dinner = "slot-2";
    let rule = |slot: &str, effort| SlotRule { slot_id: slot.to_owned(), max_effort: effort };
    let weekday = vec![rule(dinner, Effort::Normal)];
    Settings {
        slots: vec![Slot { id: lunch.into(), name: "Mittag".into() }, Slot { id: dinner.into(), name: "Abend".into() }],
        week: vec![
            weekday.clone(),
            weekday.clone(),
            weekday.clone(),
            weekday.clone(),
            weekday,
            vec![rule(lunch, Effort::Quick), rule(dinner, Effort::Elaborate)],
            vec![rule(lunch, Effort::Elaborate), rule(dinner, Effort::Quick)],
        ],
        horizon_days: 14,
        min_repeat_days: 5,
    }
}

pub fn create_empty_plan() -> MealPlan {
    MealPlan { meals: vec![], settings: create_default_settings(), entries: vec![] }
}

/// A fresh id with the given prefix that is not used anywhere in the plan.
pub fn next_id(plan: &MealPlan, prefix: &str) -> String {
    let ids: HashSet<&str> =
        plan.meals.iter().map(|m| m.id.as_str()).chain(plan.settings.slots.iter().map(|s| s.id.as_str())).collect();
    (1..).map(|n| format!("{prefix}-{n}")).find(|id| !ids.contains(id.as_str())).expect("endless ids")
}

fn move_item<T>(list: &mut [T], index: Option<usize>, delta: i64) {
    let Some(index) = index else { return };
    let target = index as i64 + delta;
    if target >= 0 && (target as usize) < list.len() {
        list.swap(index, target as usize);
    }
}

/// Entries sorted by date and then by the order of the slots during the day.
pub fn sort_entries(settings: &Settings, entries: &mut [PlanEntry]) {
    let order: HashMap<&str, usize> = settings.slots.iter().enumerate().map(|(i, s)| (s.id.as_str(), i)).collect();
    let rank = |e: &PlanEntry| order.get(e.slot_id.as_str()).copied().unwrap_or(0);
    entries.sort_by(|a, b| a.date.cmp(&b.date).then(rank(a).cmp(&rank(b))));
}

fn sorted(plan: &mut MealPlan) {
    let settings = plan.settings.clone();
    sort_entries(&settings, &mut plan.entries);
}

// Meals

pub fn create_meal(plan: &MealPlan, name: &str) -> Meal {
    Meal {
        id: next_id(plan, "meal"),
        name: name.to_owned(),
        frequency: Frequency::Regular,
        effort: Effort::Normal,
        category: None,
        tags: vec![],
        slot_ids: vec![],
        active: true,
        last_cooked: None,
        note: String::new(),
        ingredients: String::new(),
        recipe: String::new(),
        photo_id: None,
        ingredient_photos: vec![],
        recipe_photos: vec![],
        favorite: false,
        dropped: false,
        source: None,
        published: None,
    }
}

pub fn add_meal(plan: &mut MealPlan, name: &str) -> String {
    let meal = create_meal(plan, name);
    let id = meal.id.clone();
    plan.meals.push(meal);
    id
}

pub fn update_meal(plan: &mut MealPlan, id: &str, change: impl FnOnce(&mut Meal)) {
    if let Some(meal) = plan.meals.iter_mut().find(|m| m.id == id) {
        change(meal);
    }
}

/// Removes a meal together with every plan entry that uses it, past ones included.
pub fn remove_meal(plan: &mut MealPlan, id: &str) {
    plan.meals.retain(|m| m.id != id);
    plan.entries.retain(|e| e.meal_id.as_deref() != Some(id));
}

pub fn move_meal(plan: &mut MealPlan, id: &str, delta: i64) {
    let index = plan.meals.iter().position(|m| m.id == id);
    move_item(&mut plan.meals, index, delta);
}

/// Splits a comma-separated input into clean, unique tags.
pub fn parse_tags(input: &str) -> Vec<String> {
    let mut tags: Vec<String> = Vec::new();
    for tag in input.split(',').map(str::trim).filter(|t| !t.is_empty()) {
        if !tags.iter().any(|t| t == tag) {
            tags.push(tag.to_owned());
        }
    }
    tags
}

// Slots and the week

pub fn set_horizon_days(plan: &mut MealPlan, days: i64) {
    plan.settings.horizon_days = days;
}

pub fn set_min_repeat_days(plan: &mut MealPlan, days: i64) {
    plan.settings.min_repeat_days = days;
}

/// Adds a slot; it is not planned on any weekday until switched on.
pub fn add_slot(plan: &mut MealPlan) {
    let slot = Slot { id: next_id(plan, "slot"), name: "Neue Mahlzeit".into() };
    plan.settings.slots.push(slot);
}

pub fn rename_slot(plan: &mut MealPlan, id: &str, name: &str) {
    if let Some(slot) = plan.settings.slots.iter_mut().find(|s| s.id == id) {
        slot.name = name.to_owned();
    }
}

pub fn move_slot(plan: &mut MealPlan, id: &str, delta: i64) {
    let index = plan.settings.slots.iter().position(|s| s.id == id);
    move_item(&mut plan.settings.slots, index, delta);
    sorted(plan);
}

/// Removes a slot everywhere: from the week, from meals and every entry in it.
pub fn remove_slot(plan: &mut MealPlan, id: &str) {
    for meal in &mut plan.meals {
        meal.slot_ids.retain(|s| s != id);
    }
    plan.settings.slots.retain(|s| s.id != id);
    for rules in &mut plan.settings.week {
        rules.retain(|r| r.slot_id != id);
    }
    plan.entries.retain(|e| e.slot_id != id);
}

/// Plans a slot on a weekday with the given maximum effort, or not at all (None).
pub fn set_slot_rule(plan: &mut MealPlan, weekday: usize, slot_id: &str, max_effort: Option<Effort>) {
    let order: HashMap<String, usize> =
        plan.settings.slots.iter().enumerate().map(|(i, s)| (s.id.clone(), i)).collect();
    let Some(rules) = plan.settings.week.get_mut(weekday) else { return };
    rules.retain(|r| r.slot_id != slot_id);
    if let Some(max_effort) = max_effort {
        rules.push(SlotRule { slot_id: slot_id.to_owned(), max_effort });
    }
    rules.sort_by_key(|r| order.get(&r.slot_id).copied().unwrap_or(0));
}

// Entries

pub fn find_entry<'a>(plan: &'a MealPlan, date: &str, slot_id: &str) -> Option<&'a PlanEntry> {
    plan.entries.iter().find(|e| e.date == date && e.slot_id == slot_id)
}

/// What goes into a slot.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum EntryContent {
    Meal(String),
    Out,
    Leftovers,
}

/// Puts something into a slot (or clears it with None). A choice made by hand is pinned.
pub fn set_entry(plan: &mut MealPlan, date: &str, slot_id: &str, content: Option<EntryContent>, pinned: bool) {
    plan.entries.retain(|e| !(e.date == date && e.slot_id == slot_id));
    if let Some(content) = content {
        let (kind, meal_id) = match content {
            EntryContent::Meal(id) => (EntryKind::Meal, Some(id)),
            EntryContent::Out => (EntryKind::Out, None),
            EntryContent::Leftovers => (EntryKind::Leftovers, None),
        };
        plan.entries.push(PlanEntry { date: date.to_owned(), slot_id: slot_id.to_owned(), kind, meal_id, pinned });
    }
    sorted(plan);
}

pub fn toggle_pinned(plan: &mut MealPlan, date: &str, slot_id: &str) {
    for entry in plan.entries.iter_mut().filter(|e| e.date == date && e.slot_id == slot_id) {
        entry.pinned = !entry.pinned;
    }
}

/// A place in the plan: a slot on a day.
#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SlotRef {
    pub date: IsoDate,
    pub slot_id: String,
}

/// Exchanges the contents of two slots (one may be empty). Both are pinned afterwards: they were placed by hand.
pub fn swap_entries(plan: &mut MealPlan, a: &SlotRef, b: &SlotRef) {
    if a == b {
        return;
    }
    let is = |e: &PlanEntry, r: &SlotRef| e.date == r.date && e.slot_id == r.slot_id;
    for entry in &mut plan.entries {
        let target = if is(entry, a) {
            b
        } else if is(entry, b) {
            a
        } else {
            continue;
        };
        entry.date = target.date.clone();
        entry.slot_id = target.slot_id.clone();
        entry.pinned = true;
    }
    sorted(plan);
}

// Recipes of other households

/// Copies the parts of a meal that an imported recipe determines.
fn apply_recipe_fields(meal: &mut Meal, recipe: &SharedRecipe) {
    meal.name = recipe.name.clone();
    meal.effort = recipe.effort;
    meal.category = recipe.category;
    meal.tags = recipe.tags.clone();
    meal.ingredients = recipe.ingredients.clone();
    meal.recipe = recipe.recipe.clone();
    meal.photo_id = recipe.photo_id.clone();
    meal.ingredient_photos = recipe.ingredient_photos.clone();
    meal.recipe_photos = recipe.recipe_photos.clone();
}

/// The meal that was imported from this recipe, if any.
pub fn imported_meal<'a>(plan: &'a MealPlan, household_id: &str, recipe_id: &str) -> Option<&'a Meal> {
    plan.meals
        .iter()
        .find(|m| m.source.as_ref().is_some_and(|s| s.household_id == household_id && s.recipe_id == recipe_id))
}

/// Gives a recipe of another household the star, which takes it in, and returns the meal's id.
/// It stays linked: new versions arrive by themselves and it cannot be changed here. `copy` makes an
/// independent meal of this household instead.
pub fn import_recipe(plan: &mut MealPlan, recipe: &SharedRecipe, copy: bool) -> String {
    if !copy && let Some(existing) = imported_meal(plan, &recipe.household_id, &recipe.recipe_id) {
        let id = existing.id.clone();
        update_meal(plan, &id, |m| m.set_favorite(true));
        return id;
    }
    let mut meal = create_meal(plan, &recipe.name);
    apply_recipe_fields(&mut meal, recipe);
    meal.source = (!copy).then(|| MealSource {
        household_id: recipe.household_id.clone(),
        recipe_id: recipe.recipe_id.clone(),
        version: recipe.version,
    });
    let id = meal.id.clone();
    plan.meals.push(meal);
    id
}

/// Turns an imported meal into this household's own, which can be changed and no longer follows the original.
pub fn detach_meal(plan: &mut MealPlan, id: &str) {
    update_meal(plan, id, |m| {
        m.favorite = m.is_favorite();
        m.dropped = false;
        m.source = None;
    });
}

/// Brings imported meals up to the newest published version; plan entries and planning settings stay.
/// Returns true if anything changed.
pub fn apply_recipe_updates(plan: &mut MealPlan, recipes: &[SharedRecipe]) -> bool {
    let mut changed = false;
    for meal in &mut plan.meals {
        let Some(source) = meal.source.clone() else { continue };
        let Some(recipe) =
            recipes.iter().find(|r| r.household_id == source.household_id && r.recipe_id == source.recipe_id)
        else {
            continue;
        };
        if recipe.version <= source.version {
            continue;
        }
        apply_recipe_fields(meal, recipe);
        meal.source = Some(MealSource { version: recipe.version, ..source });
        changed = true;
    }
    changed
}

/// True if the meal differs from what was published last time.
pub fn changed_since_published(meal: &Meal, recipe: &SharedRecipe) -> bool {
    meal.name.trim() != recipe.name
        || meal.effort != recipe.effort
        || meal.category != recipe.category
        || meal.tags != recipe.tags
        || meal.ingredients != recipe.ingredients
        || meal.recipe != recipe.recipe
        || meal.published.as_ref().is_none_or(|p| {
            meal.photo_id != p.photo_id
                || meal.ingredient_photos != p.ingredient_photos
                || meal.recipe_photos != p.recipe_photos
        })
}
