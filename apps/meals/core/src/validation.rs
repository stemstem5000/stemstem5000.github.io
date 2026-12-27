//! Validation of user input. Every plan passes through here before it is
//! saved, so suggestions and history always rest on consistent data.

use spaces_core::lang::tr;
use spaces_core::trf;
use std::collections::HashSet;

use serde::de::DeserializeOwned;
use serde_json::Value;

use crate::dates::is_iso_date;
use crate::model::{EntryKind, MealPlan};
use crate::recipe_text::{MAX_INGREDIENTS_LENGTH, split_recipe};

pub const MAX_HORIZON_DAYS: i64 = 60;
pub const MAX_REPEAT_DAYS: i64 = 60;
pub const MAX_RECIPE_LENGTH: usize = 20_000;
pub const MAX_NOTE_LENGTH: usize = 500;

pub use recipes::photos::MAX_PAGE_PHOTOS;
pub use spaces_core::{ValidationIssue, is_hex_id, js_length};

/// A valid, normalized plan (ids, names and tags trimmed), or everything that is wrong with it.
pub type ValidationResult = Result<MealPlan, Vec<ValidationIssue>>;

#[derive(Default)]
pub(crate) struct Issues(pub(crate) Vec<ValidationIssue>);

impl Issues {
    pub(crate) fn add(&mut self, path: impl Into<String>, message: impl Into<String>) {
        self.0.push(ValidationIssue::new(path, message));
    }

    /// Trims the text and checks its length; returns the trimmed text.
    pub(crate) fn text(&mut self, path: String, value: &str, empty: &str, max: usize) -> String {
        let trimmed = value.trim();
        if trimmed.is_empty() {
            self.add(path, empty);
        } else if js_length(trimmed) > max {
            self.add(path, trf!("Höchstens {max} Zeichen", "At most {max} characters"));
        }
        trimmed.to_owned()
    }

    pub(crate) fn max_length(&mut self, path: String, value: &str, max: usize) {
        if js_length(value) > max {
            self.add(path, trf!("Höchstens {max} Zeichen", "At most {max} characters"));
        }
    }

    fn id(&mut self, path: String, value: &str) -> String {
        self.text(path, value, tr("ID fehlt", "ID missing"), 64)
    }
}

fn join(prefix: &str, path: &str) -> String {
    match (prefix.is_empty(), path.is_empty()) {
        (true, _) => path.to_owned(),
        (false, true) => prefix.to_owned(),
        (false, false) => format!("{prefix}.{path}"),
    }
}

/// Checks a plan and returns it normalized.
pub fn validate_meal_plan(plan: &MealPlan) -> ValidationResult {
    let mut issues = Issues::default();
    let normalized = check_plan(plan, "", &mut issues);
    if issues.0.is_empty() { Ok(normalized) } else { Err(issues.0) }
}

/// Reads and checks a plan from raw JSON (a file, the browser storage, a decrypted household).
pub fn validate_meal_plan_value(value: Value) -> ValidationResult {
    let plan = plan_from_value(value, "").map_err(|issue| vec![issue])?;
    validate_meal_plan(&plan)
}

/// Meals saved before ingredients had their own field: their recipe is split at its headings.
pub(crate) fn upgrade_plan_value(value: &mut Value) {
    let Some(meals) = value.get_mut("meals").and_then(Value::as_array_mut) else { return };
    for meal in meals.iter_mut().filter_map(Value::as_object_mut) {
        if meal.contains_key("ingredients") {
            continue;
        }
        let Some(recipe) = meal.get("recipe").and_then(Value::as_str) else { continue };
        let (ingredients, recipe) = split_recipe(recipe);
        meal.insert("ingredients".into(), ingredients.into());
        meal.insert("recipe".into(), recipe.into());
    }
}

pub(crate) fn plan_from_value(mut value: Value, prefix: &str) -> Result<MealPlan, ValidationIssue> {
    upgrade_plan_value(&mut value);
    deserialize(value, prefix)
}

/// Deserializes with the path of the first problem, e.g. `meals.0.name`.
pub(crate) fn deserialize<T: DeserializeOwned>(value: Value, prefix: &str) -> Result<T, ValidationIssue> {
    serde_path_to_error::deserialize(value).map_err(|error| {
        use serde_path_to_error::Segment;
        let segments: Vec<String> = error
            .path()
            .iter()
            .filter_map(|segment| match segment {
                Segment::Seq { index } => Some(index.to_string()),
                Segment::Map { key } => Some(key.clone()),
                Segment::Enum { variant } => Some(variant.clone()),
                Segment::Unknown => None,
            })
            .collect();
        ValidationIssue::new(
            join(prefix, &segments.join(".")),
            trf!("Ungültiger Wert ({})", "Invalid value ({})", error.inner()),
        )
    })
}

/// Checks `plan` with all paths below `prefix`; returns the normalized plan.
pub(crate) fn check_plan(plan: &MealPlan, prefix: &str, issues: &mut Issues) -> MealPlan {
    let at = |path: String| join(prefix, &path);
    let mut plan = plan.clone();

    for (i, meal) in plan.meals.iter_mut().enumerate() {
        let path = |field: &str| at(format!("meals.{i}.{field}"));
        meal.id = issues.id(path("id"), &meal.id);
        meal.name = issues.text(path("name"), &meal.name, tr("Name fehlt", "Name missing"), 100);
        if meal.tags.len() > 20 {
            issues.add(path("tags"), tr("Höchstens 20 Stichworte", "At most 20 tags"));
        }
        for (t, tag) in meal.tags.iter_mut().enumerate() {
            *tag = issues.text(path(&format!("tags.{t}")), tag, tr("Stichwort fehlt", "Tag is missing"), 30);
        }
        for (s, slot_id) in meal.slot_ids.iter_mut().enumerate() {
            *slot_id = issues.id(path(&format!("slotIds.{s}")), slot_id);
        }
        if meal.last_cooked.as_deref().is_some_and(|d| !is_iso_date(d)) {
            issues.add(path("lastCooked"), tr("Datum ungültig", "Invalid date"));
        }
        issues.max_length(path("note"), &meal.note, MAX_NOTE_LENGTH);
        issues.max_length(path("ingredients"), &meal.ingredients, MAX_INGREDIENTS_LENGTH);
        issues.max_length(path("recipe"), &meal.recipe, MAX_RECIPE_LENGTH);
        if meal.photo_id.as_deref().is_some_and(|id| !is_hex_id(id)) {
            issues.add(path("photoId"), tr("Foto-ID ungültig", "Invalid photo ID"));
        }
        for (field, photos) in [("ingredientPhotos", &meal.ingredient_photos), ("recipePhotos", &meal.recipe_photos)] {
            if photos.len() > MAX_PAGE_PHOTOS {
                issues.add(path(field), trf!("Höchstens {MAX_PAGE_PHOTOS} Fotos", "At most {MAX_PAGE_PHOTOS} photos"));
            }
            if photos.iter().any(|id| !is_hex_id(id)) {
                issues.add(path(field), tr("Foto-ID ungültig", "Invalid photo ID"));
            }
        }
        if let Some(source) = &meal.source
            && (!is_hex_id(&source.household_id) || !is_hex_id(&source.recipe_id) || source.version < 1)
        {
            issues.add(path("source"), tr("Herkunft ungültig", "Invalid origin"));
        }
        if let Some(published) = &meal.published
            && (!is_hex_id(&published.recipe_id) || published.photo_id.as_deref().is_some_and(|id| !is_hex_id(id)))
        {
            issues.add(path("published"), tr("Veröffentlichung ungültig", "Invalid publication"));
        }
    }

    let settings = &mut plan.settings;
    if settings.slots.is_empty() {
        issues.add(at("settings.slots".into()), tr("Mindestens eine Mahlzeit pro Tag", "At least one meal per day"));
    }
    for (i, slot) in settings.slots.iter_mut().enumerate() {
        slot.id = issues.id(at(format!("settings.slots.{i}.id")), &slot.id);
        slot.name =
            issues.text(at(format!("settings.slots.{i}.name")), &slot.name, tr("Name fehlt", "Name missing"), 100);
    }
    if settings.week.len() != 7 {
        issues.add(at("settings.week".into()), tr("Sieben Wochentage erwartet", "Seven weekdays expected"));
    }
    for (day, rules) in settings.week.iter_mut().enumerate() {
        for (r, rule) in rules.iter_mut().enumerate() {
            rule.slot_id = issues.id(at(format!("settings.week.{day}.{r}.slotId")), &rule.slot_id);
        }
    }
    let horizon = settings.horizon_days;
    if horizon < 1 {
        issues.add(at("settings.horizonDays".into()), tr("Mindestens 1 Tag", "At least 1 day"));
    } else if horizon > MAX_HORIZON_DAYS {
        issues.add(
            at("settings.horizonDays".into()),
            trf!("Höchstens {MAX_HORIZON_DAYS} Tage", "At most {MAX_HORIZON_DAYS} days"),
        );
    }
    let repeat = settings.min_repeat_days;
    if repeat < 0 {
        issues.add(at("settings.minRepeatDays".into()), tr("Darf nicht negativ sein", "Cannot be negative"));
    } else if repeat > MAX_REPEAT_DAYS {
        issues.add(
            at("settings.minRepeatDays".into()),
            trf!("Höchstens {MAX_REPEAT_DAYS} Tage", "At most {MAX_REPEAT_DAYS} days"),
        );
    }

    for (i, entry) in plan.entries.iter_mut().enumerate() {
        if !is_iso_date(&entry.date) {
            issues.add(at(format!("entries.{i}.date")), tr("Datum ungültig", "Invalid date"));
        }
        entry.slot_id = issues.id(at(format!("entries.{i}.slotId")), &entry.slot_id);
        if let Some(meal_id) = &mut entry.meal_id {
            *meal_id = issues.id(at(format!("entries.{i}.mealId")), meal_id);
        }
    }

    check_references(&plan, &at, issues);
    plan
}

fn check_references(plan: &MealPlan, at: &impl Fn(String) -> String, issues: &mut Issues) {
    let mut ids = HashSet::new();
    let mut unique = |value: &str, path: String, issues: &mut Issues| {
        if !ids.insert(value.to_owned()) {
            issues.add(path, trf!("Doppelte ID \"{value}\"", "Duplicate ID \"{value}\""));
        }
    };
    for (i, meal) in plan.meals.iter().enumerate() {
        unique(&meal.id, at(format!("meals.{i}.id")), issues);
    }
    for (i, slot) in plan.settings.slots.iter().enumerate() {
        unique(&slot.id, at(format!("settings.slots.{i}.id")), issues);
    }

    let slot_ids: HashSet<&str> = plan.settings.slots.iter().map(|s| s.id.as_str()).collect();
    let meal_ids: HashSet<&str> = plan.meals.iter().map(|m| m.id.as_str()).collect();

    for (i, meal) in plan.meals.iter().enumerate() {
        for (s, slot_id) in meal.slot_ids.iter().enumerate() {
            if !slot_ids.contains(slot_id.as_str()) {
                issues.add(at(format!("meals.{i}.slotIds.{s}")), tr("Unbekannte Mahlzeit", "Unknown meal"));
            }
        }
    }
    for (day, rules) in plan.settings.week.iter().enumerate() {
        let mut seen = HashSet::new();
        for (r, rule) in rules.iter().enumerate() {
            let path = at(format!("settings.week.{day}.{r}.slotId"));
            if !slot_ids.contains(rule.slot_id.as_str()) {
                issues.add(path.clone(), tr("Unbekannte Mahlzeit", "Unknown meal"));
            }
            if !seen.insert(rule.slot_id.as_str()) {
                issues.add(path, tr("Doppelt", "Duplicate"));
            }
        }
    }
    let mut keys = HashSet::new();
    for (i, entry) in plan.entries.iter().enumerate() {
        let path = at(format!("entries.{i}"));
        if !slot_ids.contains(entry.slot_id.as_str()) {
            issues.add(format!("{path}.slotId"), tr("Unbekannte Mahlzeit", "Unknown meal"));
        }
        let known_meal = entry.meal_id.as_deref().is_some_and(|id| meal_ids.contains(id));
        if entry.kind == EntryKind::Meal && !known_meal {
            issues.add(format!("{path}.mealId"), tr("Unbekanntes Gericht", "Unknown dish"));
        }
        if entry.kind != EntryKind::Meal && entry.meal_id.is_some() {
            issues.add(format!("{path}.mealId"), tr("Nur bei einem Gericht erlaubt", "Only allowed for a dish"));
        }
        if !keys.insert(format!("{}|{}", entry.date, entry.slot_id)) {
            issues.add(path, trf!("Doppelter Eintrag am {}", "Duplicate entry on {}", entry.date));
        }
    }
}
