//! Dates, edits, validation, recipe text, suggestion, merging and the small helpers
//! (ported from the Vitest tests of the TypeScript app).

mod common;

use common::{MONDAY, large_plan, test_plan};
use mahlzeiten_core::dates::*;
use mahlzeiten_core::dish_emoji::dish_emoji;
use mahlzeiten_core::format::format_ago;
use mahlzeiten_core::recipe_text::*;
use mahlzeiten_core::suggest::rank_meals;
use mahlzeiten_core::*;
use serde_json::json;

fn entry(date: &str, slot: &str, kind: EntryKind, meal: Option<&str>, pinned: bool) -> PlanEntry {
    PlanEntry { date: date.into(), slot_id: slot.into(), kind, meal_id: meal.map(str::to_owned), pinned }
}

fn meal_entry(plan: &mut MealPlan, date: &str, slot: &str, meal: &str, pinned: bool) {
    set_entry(plan, date, slot, Some(EntryContent::Meal(meal.into())), pinned);
}

fn issue_paths(result: ValidationResult) -> Vec<String> {
    result.err().unwrap_or_default().into_iter().map(|i| i.path).collect()
}

#[test]
fn adds_days_across_months_years_and_daylight_saving_time() {
    assert_eq!(add_days("2026-12-30", 3), "2027-01-02");
    assert_eq!(add_days("2027-03-27", 2), "2027-03-29");
    assert_eq!(add_days("2026-03-01", -1), "2026-02-28");
    assert_eq!(days_between("2026-12-14", "2026-12-28"), 14);
    assert_eq!(days_between("2026-12-28", "2026-12-14"), -14);
}

#[test]
fn knows_weekdays_and_iso_weeks() {
    assert_eq!(weekday_index("2026-12-14"), 0);
    assert_eq!(weekday_index("2026-12-20"), 6);
    assert_eq!(iso_week("2026-12-14"), 51);
    assert_eq!(iso_week("2027-01-01"), 53);
    assert_eq!(iso_week("2027-01-04"), 1);
}

#[test]
fn validates_dates_and_builds_ranges() {
    assert!(!is_iso_date("2026-02-29"));
    assert!(is_iso_date("2028-02-29"));
    assert!(!is_iso_date("14.12.2026"));
    assert_eq!(date_range("2026-12-31", 3), ["2026-12-31", "2027-01-01", "2027-01-02"]);
    assert_eq!(iso_datetime_millis("1970-01-02T00:00:01.5Z"), Some(86_401_500));
    assert_eq!(millis_to_iso(86_401_500), "1970-01-02T00:00:01.500Z");
    assert!(is_iso_datetime("2026-11-28T10:00:00.000Z"));
    assert!(!is_iso_datetime("2026-11-28T10:00:00+01:00"));
}

#[test]
fn adds_meals_with_fresh_ids() {
    let mut plan = test_plan();
    let id = add_meal(&mut plan, "Suppe");
    let added = plan.meals.last().unwrap();
    assert_eq!((&added.id, added.name.as_str(), added.active), (&id, "Suppe", true));
    assert!(validate_meal_plan(&plan).is_ok());
}

#[test]
fn removing_a_meal_removes_its_entries() {
    let mut plan = test_plan();
    meal_entry(&mut plan, MONDAY, "slot-2", "meal-1", true);
    remove_meal(&mut plan, "meal-1");
    assert!(plan.entries.is_empty());
    assert!(validate_meal_plan(&plan).is_ok());
}

#[test]
fn removing_a_slot_cleans_up_the_week_meals_and_entries() {
    let mut plan = test_plan();
    set_entry(&mut plan, "2026-12-19", "slot-1", Some(EntryContent::Leftovers), true);
    remove_slot(&mut plan, "slot-1");
    assert!(!plan.settings.week.iter().flatten().any(|r| r.slot_id == "slot-1"));
    assert!(plan.meal("meal-8").unwrap().slot_ids.is_empty());
    assert!(plan.entries.is_empty());
    assert!(validate_meal_plan(&plan).is_ok());
}

#[test]
fn switches_slots_on_and_off_per_weekday_in_the_order_of_the_day() {
    let mut plan = test_plan();
    add_slot(&mut plan);
    plan.settings.slots[2].id = "slot-3".into();
    set_slot_rule(&mut plan, 0, "slot-1", Some(Effort::Quick));
    set_slot_rule(&mut plan, 0, "slot-3", Some(Effort::Normal));
    let ids = |p: &MealPlan| p.settings.week[0].iter().map(|r| r.slot_id.clone()).collect::<Vec<_>>();
    assert_eq!(ids(&plan), ["slot-1", "slot-2", "slot-3"]);
    set_slot_rule(&mut plan, 0, "slot-2", None);
    assert_eq!(ids(&plan), ["slot-1", "slot-3"]);
}

#[test]
fn swaps_entries_also_into_an_empty_slot_and_pins_both() {
    let mut plan = test_plan();
    meal_entry(&mut plan, MONDAY, "slot-2", "meal-1", false);
    meal_entry(&mut plan, "2026-12-15", "slot-2", "meal-2", false);
    let (monday, tuesday) = (
        SlotRef { date: MONDAY.into(), slot_id: "slot-2".into() },
        SlotRef { date: "2026-12-15".into(), slot_id: "slot-2".into() },
    );
    let mut swapped = plan.clone();
    swap_entries(&mut swapped, &monday, &tuesday);
    let at = |p: &MealPlan, d: &str, s: &str| find_entry(p, d, s).map(|e| (e.meal_id.clone().unwrap(), e.pinned));
    assert_eq!(at(&swapped, MONDAY, "slot-2"), Some(("meal-2".into(), true)));
    assert_eq!(at(&swapped, "2026-12-15", "slot-2"), Some(("meal-1".into(), true)));

    let mut moved = plan.clone();
    swap_entries(&mut moved, &monday, &SlotRef { date: "2026-12-20".into(), slot_id: "slot-1".into() });
    assert_eq!(at(&moved, MONDAY, "slot-2"), None);
    assert_eq!(at(&moved, "2026-12-20", "slot-1").unwrap().0, "meal-1");
}

#[test]
fn pins_and_unpins_and_clears_a_slot() {
    let mut plan = test_plan();
    meal_entry(&mut plan, MONDAY, "slot-2", "meal-1", false);
    let mut pinned = plan.clone();
    toggle_pinned(&mut pinned, MONDAY, "slot-2");
    assert!(find_entry(&pinned, MONDAY, "slot-2").unwrap().pinned);
    set_entry(&mut plan, MONDAY, "slot-2", None, true);
    assert!(plan.entries.is_empty());
}

#[test]
fn parses_tags() {
    assert_eq!(parse_tags(" vegetarisch, Fisch,, vegetarisch ,"), ["vegetarisch", "Fisch"]);
}

#[test]
fn rejects_entries_that_point_nowhere_duplicates_and_bad_numbers() {
    let mut plan = test_plan();
    plan.settings.horizon_days = 0;
    plan.entries = vec![
        entry(MONDAY, "slot-2", EntryKind::Meal, Some("meal-99"), false),
        entry(MONDAY, "slot-2", EntryKind::Out, None, true),
        entry("2026-13-01", "slot-9", EntryKind::Out, Some("meal-1"), true),
    ];
    let paths = issue_paths(validate_meal_plan(&plan));
    for expected in [
        "settings.horizonDays",
        "entries.0.mealId",
        "entries.1",
        "entries.2.date",
        "entries.2.slotId",
        "entries.2.mealId",
    ] {
        assert!(paths.contains(&expected.to_owned()), "{expected} missing in {paths:?}");
    }
}

#[test]
fn requires_a_name_for_every_meal() {
    let mut plan = test_plan();
    plan.meals.truncate(1);
    plan.meals[0].name = "  ".into();
    assert!(issue_paths(validate_meal_plan(&plan)).contains(&"meals.0.name".to_owned()));
}

const OLD: &str = "Für 4 Personen\n\nZutaten\n- 400 g Pasta\n- 1 Zwiebel\n\nZubereitung\n1. Kochen.\n2. Essen.";

#[test]
fn recipe_text_is_split_at_its_headings() {
    assert_eq!(
        split_recipe(OLD),
        ("Für 4 Personen\n- 400 g Pasta\n- 1 Zwiebel".into(), "1. Kochen.\n2. Essen.".into())
    );
    assert_eq!(split_recipe("Einfach kochen."), (String::new(), "Einfach kochen.".into()));
    assert_eq!(split_recipe("Zutaten\n- Reis"), (String::new(), "Zutaten\n- Reis".into()));
}

#[test]
fn shows_ingredients_without_list_markers_with_headings() {
    let lines = ingredient_lines("Für 4 Personen\n- 400 g Pasta\n\nFür die Sauce:\n* 1 Zwiebel");
    let simple: Vec<(IngredientKind, &str)> = lines.iter().map(|l| (l.kind, l.text.as_str())).collect();
    assert_eq!(
        simple,
        [
            (IngredientKind::Note, "Für 4 Personen"),
            (IngredientKind::Item, "400 g Pasta"),
            (IngredientKind::Heading, "Für die Sauce"),
            (IngredientKind::Item, "1 Zwiebel"),
        ]
    );
}

#[test]
fn old_meals_are_split_when_read_and_new_ones_kept() {
    let mut value = serde_json::to_value(test_plan()).unwrap();
    for (i, meal) in value["meals"].as_array_mut().unwrap().iter_mut().enumerate() {
        let meal = meal.as_object_mut().unwrap();
        meal.remove("ingredients");
        if i == 0 {
            meal.insert("recipe".into(), OLD.into());
        }
    }
    let plan = validate_meal_plan_value(value).unwrap();
    assert_eq!(plan.meals[0].ingredients, "Für 4 Personen\n- 400 g Pasta\n- 1 Zwiebel");
    assert_eq!(plan.meals[0].recipe, "1. Kochen.\n2. Essen.");
    assert_eq!(plan.meals[1].ingredients, "");

    let mut current = test_plan();
    current.meals[0].recipe = OLD.into();
    assert_eq!(validate_meal_plan_value(serde_json::to_value(&current).unwrap()).unwrap().meals[0].recipe, OLD);
}

#[test]
fn meals_saved_before_recipes_and_photos_get_defaults() {
    let mut value = serde_json::to_value(test_plan()).unwrap();
    for meal in value["meals"].as_array_mut().unwrap() {
        let meal = meal.as_object_mut().unwrap();
        for key in ["recipe", "photoId", "ingredients", "source", "published"] {
            meal.remove(key);
        }
    }
    let plan = validate_meal_plan_value(value).unwrap();
    assert!(plan.meals.iter().all(|m| m.recipe.is_empty() && m.photo_id.is_none()));
}

#[test]
fn examples_are_split() {
    let plan = create_example_plan();
    let curry = plan.meals.iter().find(|m| m.name.starts_with("Gemüsecurry")).unwrap();
    assert!(curry.ingredients.contains("400 ml Kokosmilch"));
    assert!(curry.recipe.starts_with("1. Reis"));
}

#[test]
fn links_in_text_are_found_without_trailing_punctuation() {
    let parts = linked_text("Siehe https://example.org/rezept?id=1. Danke");
    assert_eq!(
        parts,
        [
            TextPart::Text("Siehe ".into()),
            TextPart::Link("https://example.org/rezept?id=1".into()),
            TextPart::Text(". Danke".into()),
        ]
    );
    assert_eq!(recipe_excerpt("- Reis\n2. Kochen", 260), "Reis · Kochen");
}

fn slots_in_horizon(plan: &MealPlan, start: &str) -> usize {
    (0..14).map(|i| rules_for_date(plan, &add_days(start, i)).len()).sum()
}

#[test]
fn suggestion_fills_every_planned_slot_and_respects_the_rules() {
    let plan = suggest_plan(&large_plan(), MONDAY, 1);
    assert_eq!(plan.entries.len(), slots_in_horizon(&plan, MONDAY));
    assert!(plan.entries.iter().all(|e| !e.pinned && e.kind == EntryKind::Meal));
    assert!(validate_meal_plan(&plan).is_ok());
    for entry in &plan.entries {
        let rule = rules_for_date(&plan, &entry.date).iter().find(|r| r.slot_id == entry.slot_id).unwrap();
        let meal = plan.meal(entry.meal_id.as_deref().unwrap()).unwrap();
        assert!(meal.effort.rank() <= rule.max_effort.rank());
        assert!(meal.slot_ids.is_empty() || meal.slot_ids.contains(&entry.slot_id));
    }
    for meal in &plan.meals {
        let mut dates: Vec<&str> =
            plan.entries.iter().filter(|e| e.meal_id.as_ref() == Some(&meal.id)).map(|e| e.date.as_str()).collect();
        dates.sort();
        for pair in dates.windows(2) {
            assert!(days_between(pair[0], pair[1]) >= plan.settings.min_repeat_days);
        }
    }
}

#[test]
fn suggestion_keeps_pinned_entries_eating_out_and_the_past() {
    let mut edited = suggest_plan(&large_plan(), MONDAY, 1);
    meal_entry(&mut edited, MONDAY, "slot-2", "meal-4", true);
    set_entry(&mut edited, &add_days(MONDAY, 1), "slot-2", Some(EntryContent::Out), true);
    meal_entry(&mut edited, &add_days(MONDAY, -1), "slot-2", "meal-1", false);
    let again = suggest_plan(&edited, MONDAY, 2);
    assert!(again.entries.contains(&entry(MONDAY, "slot-2", EntryKind::Meal, Some("meal-4"), true)));
    assert!(again.entries.contains(&entry(&add_days(MONDAY, 1), "slot-2", EntryKind::Out, None, true)));
    assert!(again.entries.contains(&entry(&add_days(MONDAY, -1), "slot-2", EntryKind::Meal, Some("meal-1"), false)));
}

#[test]
fn suggestion_is_reproducible_and_leaves_slots_open_rather_than_repeating() {
    assert_eq!(suggest_plan(&test_plan(), MONDAY, 7), suggest_plan(&test_plan(), MONDAY, 7));
    let small = suggest_plan(&test_plan(), MONDAY, 1);
    assert!(small.entries.len() <= slots_in_horizon(&small, MONDAY));
    assert!(validate_meal_plan(&small).is_ok());
}

#[test]
fn rare_meals_come_back_only_once_they_are_due() {
    // Fondue was last cooked 2026-11-20 (rare ≈ 75 days): under half its interval by 27.12., due again in January.
    let fondue = |p: &MealPlan| p.entries.iter().filter(|e| e.meal_id.as_deref() == Some("meal-5")).count();
    assert_eq!(fondue(&suggest_plan(&test_plan(), MONDAY, 1)), 0);
    assert_eq!(fondue(&suggest_plan(&test_plan(), "2027-01-18", 1)), 1);
}

#[test]
fn paused_meals_are_skipped() {
    let mut paused = test_plan();
    for meal in &mut paused.meals {
        meal.active = meal.id == "meal-4";
    }
    let result = suggest_plan(&paused, MONDAY, 1);
    assert!(result.entries.iter().all(|e| e.meal_id.as_deref() == Some("meal-4")));
    assert!(result.entries.len() <= 3);
}

#[test]
fn overdue_meals_come_first() {
    let rule = SlotRule { slot_id: "slot-2".into(), max_effort: Effort::Normal };
    let mut history = test_plan();
    history.entries = vec![
        entry(&add_days(MONDAY, -2), "slot-2", EntryKind::Meal, Some("meal-1"), false),
        entry(&add_days(MONDAY, -20), "slot-2", EntryKind::Meal, Some("meal-2"), false),
    ];
    let ranked: Vec<String> =
        rank_meals(&history, &history.entries, MONDAY, &rule, true).iter().map(|s| s.meal.id.clone()).collect();
    assert!(!ranked.contains(&"meal-1".to_owned())); // too recent
    assert_eq!(ranked[0], "meal-2"); // 20 days for a weekly meal
}

#[test]
fn suggestion_works_with_the_examples() {
    let result = suggest_plan(&create_example_plan(), MONDAY, 3);
    assert!(result.entries.len() > 14);
    assert!(validate_meal_plan(&result).is_ok());
}

#[test]
fn reroll_picks_a_different_meal_and_keeps_it_a_suggestion() {
    let plan = suggest_plan(&large_plan(), MONDAY, 1);
    let slot = SlotRef { date: MONDAY.into(), slot_id: "slot-2".into() };
    let before = find_entry(&plan, MONDAY, "slot-2").unwrap().clone();
    let rerolled = reroll_slot(&plan, &slot, 5).unwrap();
    let after = find_entry(&rerolled, MONDAY, "slot-2").unwrap();
    assert_ne!(after.meal_id, before.meal_id);
    assert!(!after.pinned);
}

#[test]
fn meal_status_derives_the_last_and_next_serving() {
    let mut plan = test_plan();
    plan.entries = vec![
        entry(&add_days(MONDAY, -10), "slot-2", EntryKind::Meal, Some("meal-3"), true),
        entry(&add_days(MONDAY, 3), "slot-2", EntryKind::Meal, Some("meal-3"), false),
    ];
    let status = meal_status(&plan, plan.meal("meal-3").unwrap(), MONDAY);
    assert_eq!(status.last_eaten.as_deref(), Some(add_days(MONDAY, -10).as_str()));
    assert_eq!(status.days_since, Some(10));
    assert_eq!(status.next_planned.as_deref(), Some(add_days(MONDAY, 3).as_str()));
    assert_eq!(status.times_eaten, 1);
    assert_eq!(meal_status(&plan, plan.meal("meal-5").unwrap(), MONDAY).last_eaten.as_deref(), Some("2026-11-20"));
    assert_eq!(meal_status(&plan, plan.meal("meal-1").unwrap(), MONDAY).due_ratio, None);
}

#[test]
fn merge_takes_changes_from_both_sides() {
    let base = test_plan();
    let mut mine = base.clone();
    meal_entry(&mut mine, MONDAY, "slot-2", "meal-1", true);
    let mut theirs = base.clone();
    add_meal(&mut theirs, "Suppe");
    set_horizon_days(&mut theirs, 21);
    let merged = merge_plans(&base, &mine, &theirs);
    assert_eq!(merged.entries.len(), 1);
    assert_eq!(merged.meals.last().unwrap().name, "Suppe");
    assert_eq!(merged.settings.horizon_days, 21);
}

#[test]
fn merge_prefers_my_change_when_both_changed_the_same_thing() {
    let base = test_plan();
    let (mut mine, mut theirs) = (base.clone(), base.clone());
    update_meal(&mut mine, "meal-1", |m| m.name = "Meine Pasta".into());
    update_meal(&mut theirs, "meal-1", |m| m.name = "Ihre Pasta".into());
    assert_eq!(merge_plans(&base, &mine, &theirs).meals[0].name, "Meine Pasta");
    let (mut slot_mine, mut slot_theirs) = (base.clone(), base.clone());
    set_entry(&mut slot_mine, MONDAY, "slot-2", Some(EntryContent::Out), true);
    set_entry(&mut slot_theirs, MONDAY, "slot-2", Some(EntryContent::Leftovers), true);
    assert_eq!(merge_plans(&base, &slot_mine, &slot_theirs).entries[0].kind, EntryKind::Out);
}

#[test]
fn merge_keeps_changes_to_different_fields_of_the_same_meal() {
    let base = test_plan();
    let (mut mine, mut theirs) = (base.clone(), base.clone());
    update_meal(&mut mine, "meal-1", |m| m.ingredients = "500 g Pasta".into());
    update_meal(&mut theirs, "meal-1", |m| {
        m.photo_id = Some("0123456789abcdef".into());
        m.effort = Effort::Quick;
    });
    let merged = merge_plans(&base, &mine, &theirs);
    let meal = merged.meal("meal-1").unwrap();
    assert_eq!(meal.ingredients, "500 g Pasta");
    assert_eq!(meal.photo_id.as_deref(), Some("0123456789abcdef"));
    assert_eq!(meal.effort, Effort::Quick);
}

#[test]
fn merge_keeps_changes_to_different_settings() {
    let base = test_plan();
    let (mut mine, mut theirs) = (base.clone(), base.clone());
    set_horizon_days(&mut mine, 21);
    let slot = base.settings.slots[0].id.clone();
    rename_slot(&mut mine, &slot, "Zmittag");
    set_min_repeat_days(&mut theirs, 9);
    set_slot_rule(&mut theirs, 0, &slot, Some(Effort::Elaborate));
    let merged = merge_plans(&base, &mine, &theirs);
    assert_eq!((merged.settings.horizon_days, merged.settings.min_repeat_days), (21, 9));
    assert_eq!(merged.settings.slots[0].name, "Zmittag");
    assert!(merged.settings.week[0].iter().any(|r| r.slot_id == slot && r.max_effort == Effort::Elaborate));
    assert_eq!(validate_meal_plan(&merged).map(|_| ()), Ok(()));
}

#[test]
fn merge_keeps_meals_and_slots_added_on_both_sides_at_once() {
    let base = test_plan();
    let (mut mine, mut theirs) = (base.clone(), base.clone());
    // Both get the same ids, as in versions before December 2026.
    let (my_meal, their_meal) = ("meal-9".to_owned(), "meal-9".to_owned());
    add_meal(&mut mine, "Suppe");
    add_meal(&mut theirs, "Salat");
    mine.meals.last_mut().unwrap().id = my_meal.clone();
    theirs.meals.last_mut().unwrap().id = their_meal.clone();
    meal_entry(&mut mine, MONDAY, "slot-2", &my_meal, true);
    meal_entry(&mut theirs, "2026-12-16", "slot-2", &their_meal, true);
    add_slot(&mut mine);
    add_slot(&mut theirs);
    let my_slot = "slot-3".to_owned();
    mine.settings.slots.last_mut().unwrap().id = my_slot.clone();
    theirs.settings.slots.last_mut().unwrap().id = my_slot.clone();
    rename_slot(&mut mine, &my_slot, "Znüni");
    rename_slot(&mut theirs, &my_slot, "Zvieri");
    set_slot_rule(&mut mine, 2, &my_slot, Some(Effort::Quick));

    let merged = merge_plans(&base, &mine, &theirs);
    let name_of = |id: &Option<String>| merged.meal(id.as_deref().unwrap()).unwrap().name.clone();
    assert!(merged.meals.iter().any(|m| m.name == "Suppe") && merged.meals.iter().any(|m| m.name == "Salat"));
    assert_eq!(name_of(&find_entry(&merged, MONDAY, "slot-2").unwrap().meal_id), "Suppe");
    assert_eq!(name_of(&find_entry(&merged, "2026-12-16", "slot-2").unwrap().meal_id), "Salat");
    let names: Vec<&str> = merged.settings.slots.iter().map(|s| s.name.as_str()).collect();
    assert!(names.contains(&"Znüni") && names.contains(&"Zvieri"));
    let znueni = merged.settings.slots.iter().find(|s| s.name == "Znüni").unwrap();
    assert!(merged.settings.week[2].iter().any(|r| r.slot_id == znueni.id));
    assert_eq!(validate_meal_plan(&merged).map(|_| ()), Ok(()));
}

#[test]
fn merge_keeps_deletions_and_drops_what_points_to_deleted_things() {
    let base = test_plan();
    let mut mine = base.clone();
    meal_entry(&mut mine, MONDAY, "slot-2", "meal-1", true);
    set_entry(&mut mine, "2026-12-19", "slot-1", Some(EntryContent::Leftovers), true);
    let mut theirs = base.clone();
    remove_meal(&mut theirs, "meal-1");
    remove_slot(&mut theirs, "slot-1");
    let merged = merge_plans(&base, &mine, &theirs);
    assert!(merged.meal("meal-1").is_none());
    assert!(merged.entries.is_empty());
    assert_eq!(merged.settings.slots.len(), 1);
}

#[test]
fn dish_symbols_fit_the_dish() {
    let t = |name: &str| dish_emoji(name, &[]);
    assert_eq!(t("Spaghetti Bolognese"), Some("🍝"));
    assert_eq!(t("Älplermagronen"), Some("🍝"));
    assert_eq!(t("Gemüsecurry mit Reis"), Some("🍛"));
    assert_eq!(t("Lachs mit Ofengemüse"), Some("🐟"));
    assert_eq!(t("Ramen"), Some("🍜"));
    assert_eq!(t("Omelette mit Salat"), Some("🍳"));
    assert_eq!(t("Fondue chinoise"), Some("🍲"));
    assert_eq!(t("Raclette"), Some("🧀"));
    assert_eq!(t("Zürcher Geschnetzeltes mit Rösti"), Some("🥩"));
    assert_eq!(t("Spiegeleier auf Toast"), Some("🍳"));
    assert_eq!(t("Bibimbap"), Some("🍚"));
    assert_eq!(t("Hand Pulled Noodles"), Some("🍜"));
    assert_eq!(dish_emoji("Omas Spezial", &["Protein".into(), "Ei".into()]), Some("🍳"));
    assert_eq!(dish_emoji("Omas Spezial", &["vegetarisch".into()]), Some("🥦"));
    assert_eq!(t("Omas Spezial"), None);
    // «Breitfeld» contains «ei» but not the word «Ei».
    assert_eq!(t("Breitfeld"), None);
    let without = create_example_plan().meals.iter().filter(|m| dish_emoji(&m.name, &m.tags).is_none()).count();
    assert!(without <= 2);
}

#[test]
fn durations_read_naturally() {
    assert_eq!(format_ago(0), "heute");
    assert_eq!(format_ago(1), "gestern");
    assert_eq!(format_ago(20), "vor 20 Tagen");
    assert_eq!(format_ago(24), "vor 3 Wochen");
    assert_eq!(format_ago(100), "vor 3 Monaten");
}

#[test]
fn plans_serialize_with_the_field_order_of_the_typescript_app() {
    let mut plan = create_empty_plan();
    add_meal(&mut plan, "Suppe");
    plan.meals[0].id = "meal-1".into();
    let text = serde_json::to_string(&plan.meals[0]).unwrap();
    assert_eq!(text, json!({
        "id": "meal-1", "name": "Suppe", "frequency": "regular", "effort": "normal", "tags": [], "slotIds": [], "active": true,
        "lastCooked": null, "note": "", "ingredients": "", "recipe": "", "photoId": null, "source": null, "published": null,
    }).to_string());
}

#[test]
fn categories_follow_from_the_name_unless_chosen() {
    let categories: Vec<Category> = create_example_plan().meals.iter().map(Meal::shown_category).collect();
    use Category::*;
    assert_eq!(categories, [Pasta, Rice, Veggie, Pasta, Fish, Handheld, Rice, Handheld, Cheese, Pasta, Meat, Meat]);
    assert_eq!(guess_category("Omas Spezial", &[]), Other);
    assert_eq!(guess_category("Omas Spezial", &["vegetarisch".into()]), Veggie);

    let mut plan = create_example_plan();
    plan.meals[0].category = Some(Meat);
    let read = validate_meal_plan_value(serde_json::to_value(&plan).unwrap()).unwrap();
    assert_eq!(read.meals[0].shown_category(), Meat);
    assert_eq!(read, plan);
}

#[test]
fn favorites_are_kept_merged_and_only_written_if_set() {
    let base = test_plan();
    assert!(!serde_json::to_string(&base).unwrap().contains("favorite"));
    let (mut mine, mut theirs) = (base.clone(), base.clone());
    update_meal(&mut mine, "meal-1", |m| m.favorite = true);
    update_meal(&mut theirs, "meal-1", |m| m.name = "Ihre Pasta".into());
    let merged = merge_plans(&base, &mine, &theirs);
    assert!(merged.meals[0].favorite && merged.meals[0].name == "Ihre Pasta");
    let read: MealPlan = serde_json::from_str(&serde_json::to_string(&merged).unwrap()).unwrap();
    assert_eq!(read, merged);

    // Taking the star away on one device also survives a change on the other.
    let (mut mine, mut theirs) = (merged.clone(), merged.clone());
    update_meal(&mut mine, "meal-1", |m| m.favorite = false);
    update_meal(&mut theirs, "meal-1", |m| m.note = "Mit Salat".into());
    let merged = merge_plans(&merged, &mine, &theirs);
    assert!(!merged.meals[0].favorite && merged.meals[0].note == "Mit Salat");
}

#[test]
fn a_linked_recipe_is_a_favorite_until_its_star_is_taken_away() {
    let recipe = SharedRecipe {
        household_id: "0123456789abcdef".into(),
        recipe_id: "fedcba9876543210".into(),
        version: 1,
        name: "Krautfleckerl".into(),
        effort: Effort::Quick,
        category: None,
        tags: vec![],
        ingredients: String::new(),
        recipe: String::new(),
        photo_id: None,
        ingredient_photos: vec![],
        recipe_photos: vec![],
    };
    let mut plan = create_empty_plan();
    let id = import_recipe(&mut plan, &recipe, false);
    assert!(plan.meal(&id).unwrap().is_favorite());
    let planned = suggest_plan(&plan, MONDAY, 1);
    assert!(planned.entries.iter().any(|e| e.meal_id.as_deref() == Some(id.as_str())), "favorites are planned");

    // Without the star: no more suggestions, but the history stays, also after saving and reading.
    meal_entry(&mut plan, "2026-12-01", "slot-2", &id, true);
    update_meal(&mut plan, &id, |m| {
        m.frequency = Frequency::Rare;
        m.set_favorite(false);
    });
    let mut plan: MealPlan = serde_json::from_str(&serde_json::to_string(&plan).unwrap()).unwrap();
    assert!(!plan.meal(&id).unwrap().is_favorite());
    assert_eq!(suggest_plan(&plan, MONDAY, 1).entries, plan.entries);

    // The star again: the same meal with its settings.
    assert_eq!(import_recipe(&mut plan, &recipe, false), id);
    assert!(plan.meal(&id).unwrap().is_favorite() && plan.meal(&id).unwrap().frequency == Frequency::Rare);
    detach_meal(&mut plan, &id);
    assert!(plan.meal(&id).unwrap().source.is_none() && plan.meal(&id).unwrap().is_favorite());
}

#[test]
fn the_preparation_has_headings_steps_and_text() {
    use PreparationBlock::*;
    let steps = |list: &[(u32, &str)]| Steps(list.iter().map(|(n, t)| (*n, t.to_string())).collect());
    assert_eq!(
        preparation_blocks(
            "Am Vortag beginnen.\n\nTeig:\n1. Kneten.\nGut durch.\n\n2) Ruhen lassen.\nFüllung:\n1. Rühren.\n- Zimt\n- Zucker\n\nGuten Appetit."
        ),
        [
            Text("Am Vortag beginnen.".into()),
            Heading("Teig".into()),
            steps(&[(1, "Kneten.\nGut durch."), (2, "Ruhen lassen.")]),
            Heading("Füllung".into()),
            steps(&[(1, "Rühren.")]),
            Bullets(vec!["Zimt".into(), "Zucker".into()]),
            Text("Guten Appetit.".into()),
        ]
    );
    // Numbers go on after a heading; the same number again counts on; 1 starts anew.
    assert_eq!(
        preparation_blocks("1. a\n2. b\nSauce:\n3. c"),
        [steps(&[(1, "a"), (2, "b")]), Heading("Sauce".into()), steps(&[(3, "c")])]
    );
    assert_eq!(preparation_blocks("1. a\n1. b\n1. c"), [steps(&[(1, "a"), (2, "b"), (3, "c")])]);
    assert_eq!(preparation_blocks("1. a\n2. b\n1. c"), [steps(&[(1, "a"), (2, "b")]), steps(&[(1, "c")])]);
}

#[test]
fn ordinary_text_stays_as_it_is_written() {
    use PreparationBlock::*;
    for text in ["180 °C, 30 Minuten.", "24. Dezember: Gans\nbraten", "2.5 dl Milch", "10–12 Minuten"] {
        assert_eq!(preparation_blocks(text), [Text(text.into())], "{text}");
    }
    let long = format!("{}:", "Jetzt kommt ein ganzer Satz, der am Ende einen Doppelpunkt hat".repeat(2));
    assert_eq!(preparation_blocks(&long), [Text(long.clone())]);
    assert!(preparation_blocks(" \n ").is_empty());
}

#[test]
fn a_new_meal_never_mixes_with_one_deleted_just_before() {
    let mut base = create_empty_plan();
    let deleted = add_meal(&mut base, "Suppe");
    let mut mine = base.clone();
    remove_meal(&mut mine, &deleted);
    let added = add_meal(&mut mine, "Pizza");
    // Meanwhile someone still works on the deleted one.
    let mut theirs = base.clone();
    theirs.meals[0].ingredients = "1 l Bouillon".into();

    let merged = merge_plans(&base, &mine, &theirs);
    let meal = merged.meal(&added).unwrap();
    assert_eq!((meal.name.as_str(), meal.ingredients.as_str()), ("Pizza", ""));
}
