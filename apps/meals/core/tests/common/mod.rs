#![allow(dead_code)]

use mahlzeiten_core::{Effort, Frequency, Meal, MealPlan, create_default_settings};
#[allow(unused_imports)]
pub use spaces_core::testing::{TestCrypto, block_on};

pub fn meal(id: &str, name: &str) -> Meal {
    Meal {
        id: id.into(),
        name: name.into(),
        frequency: Frequency::Often,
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

fn with(mut meal: Meal, change: impl FnOnce(&mut Meal)) -> Meal {
    change(&mut meal);
    meal
}

fn tags(list: &[&str]) -> Vec<String> {
    list.iter().map(|t| (*t).to_owned()).collect()
}

/// A Monday.
pub const MONDAY: &str = "2026-12-14";

/// Fixed, fictional repertoire for deterministic tests (as in the Vitest fixture).
/// Default settings: slot-1 = Mittag, slot-2 = Abend.
pub fn test_plan() -> MealPlan {
    MealPlan {
        meals: vec![
            with(meal("meal-1", "Pasta"), |m| m.tags = tags(&["Pasta"])),
            with(meal("meal-2", "Curry"), |m| {
                m.effort = Effort::Quick;
                m.tags = tags(&["vegetarisch"]);
            }),
            with(meal("meal-3", "Risotto"), |m| m.frequency = Frequency::Regular),
            with(meal("meal-4", "Lasagne"), |m| {
                m.frequency = Frequency::Occasional;
                m.effort = Effort::Elaborate;
                m.tags = tags(&["Pasta"]);
            }),
            with(meal("meal-5", "Fondue"), |m| {
                m.frequency = Frequency::Rare;
                m.effort = Effort::Elaborate;
                m.last_cooked = Some("2026-11-20".into());
            }),
            with(meal("meal-6", "Omelette"), |m| m.effort = Effort::Quick),
            with(meal("meal-7", "Tacos"), |m| {
                m.frequency = Frequency::Regular;
                m.effort = Effort::Quick;
            }),
            with(meal("meal-8", "Salat"), |m| {
                m.effort = Effort::Quick;
                m.slot_ids = vec!["slot-1".into()];
            }),
        ],
        settings: create_default_settings(),
        entries: vec![],
    }
}

/// The test repertoire plus enough quick everyday meals to fill every slot.
pub fn large_plan() -> MealPlan {
    let mut plan = test_plan();
    for i in 0..10 {
        plan.meals
            .push(with(meal(&format!("meal-{}", i + 9), &format!("Alltag {}", i + 1)), |m| m.effort = Effort::Quick));
    }
    plan
}
