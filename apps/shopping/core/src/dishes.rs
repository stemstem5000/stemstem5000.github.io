//! The dishes and recipes to take ingredients from: what is planned in Kochen,
//! and all recipes of Kochen and Backen.

use backen_core::Recipe;
use backen_core::RecipeBook;
use mahlzeiten_core::dates::weekday_index;
use mahlzeiten_core::labels::weekday_short;
use mahlzeiten_core::{EntryKind, Meal, MealPlan};
use recipes::recipe_text::{IngredientKind, ingredient_lines};
use spaces_core::lang::tr;

use crate::model::{Origin, Taken};

/// A dish, planned or not.
#[derive(Clone, Debug, PartialEq)]
pub struct Dish {
    /// The id of the meal or the recipe.
    pub id: String,
    pub name: String,
    pub ingredients: String,
    /// There are photos of the ingredients, which nobody can read here.
    pub has_photos: bool,
    /// Only for a planned one.
    pub planned: Option<Planned>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Planned {
    pub entry: Taken,
    /// «Abend»; empty if there is only one meal a day.
    pub slot_name: String,
}

impl Dish {
    /// The lines that are ingredients: no headings, no «Für 4 Personen».
    pub fn lines(&self) -> impl Iterator<Item = String> + use<> {
        ingredient_lines(&self.ingredients).into_iter().filter(|l| l.kind == IngredientKind::Item).map(|l| l.text)
    }

    /// Whether there is anything to take over.
    pub fn has_ingredients(&self) -> bool {
        self.lines().next().is_some()
    }

    /// Why there is nothing to take over, or not everything.
    pub fn hint(&self) -> Option<&'static str> {
        match (self.has_ingredients(), self.has_photos) {
            (true, false) => None,
            (true, true) => Some(tr("Ein Teil der Zutaten nur als Foto", "Some of the ingredients only as a photo")),
            (false, true) => Some(tr("Zutaten nur als Foto", "Ingredients only as a photo")),
            (false, false) => Some(tr("Ohne Zutaten", "No ingredients")),
        }
    }
}

fn meal_dish(meal: &Meal) -> Dish {
    Dish {
        id: meal.id.clone(),
        name: meal.name.clone(),
        ingredients: meal.ingredients.clone(),
        has_photos: !meal.ingredient_photos.is_empty(),
        planned: None,
    }
}

fn recipe_dish(recipe: &Recipe) -> Dish {
    Dish {
        id: recipe.id.clone(),
        name: recipe.name.clone(),
        ingredients: recipe.ingredients.clone(),
        has_photos: !recipe.ingredient_photos.is_empty(),
        planned: None,
    }
}

/// A recipe somebody published in Kochen.
pub fn published_meal(recipe: &mahlzeiten_core::SharedRecipe) -> Dish {
    Dish {
        id: recipe.recipe_id.clone(),
        name: recipe.name.clone(),
        ingredients: recipe.ingredients.clone(),
        has_photos: !recipe.ingredient_photos.is_empty(),
        planned: None,
    }
}

/// A recipe somebody published in Backen.
pub fn published_recipe(recipe: &backen_core::SharedRecipe) -> Dish {
    Dish {
        id: recipe.recipe_id.clone(),
        name: recipe.name.clone(),
        ingredients: recipe.ingredients.clone(),
        has_photos: !recipe.ingredient_photos.is_empty(),
        planned: None,
    }
}

fn by_name(mut dishes: Vec<Dish>) -> Vec<Dish> {
    dishes.sort_by_key(|d| d.name.to_lowercase());
    dishes
}

/// All dishes of a household, by name; not the linked ones that lost their star.
pub fn all_meals(plan: &MealPlan) -> Vec<Dish> {
    by_name(plan.meals.iter().filter(|m| !m.dropped).map(meal_dish).collect())
}

/// All recipes of a book, by name.
pub fn all_recipes(book: &RecipeBook) -> Vec<Dish> {
    by_name(book.recipes.iter().filter(|r| !r.dropped).map(recipe_dish).collect())
}

/// What is cooked from `today` on, in the order of the plan. Leftovers and eating out need nothing.
pub fn planned_dishes(plan: &MealPlan, plan_id: &str, today: &str) -> Vec<Dish> {
    let slots = &plan.settings.slots;
    let slot_at = |id: &str| slots.iter().position(|s| s.id == id);
    let mut found: Vec<(String, usize, Dish)> = plan
        .entries
        .iter()
        .filter(|e| e.kind == EntryKind::Meal && e.date.as_str() >= today)
        .filter_map(|e| {
            let meal = plan.meal(e.meal_id.as_deref()?)?;
            let slot = slot_at(&e.slot_id);
            let slot_name =
                slot.filter(|_| slots.len() > 1).map(|i| slots[i].shown_name().to_owned()).unwrap_or_default();
            let entry = Taken {
                plan: plan_id.to_owned(),
                date: e.date.clone(),
                slot: e.slot_id.clone(),
                meal: meal.id.clone(),
            };
            let dish = Dish { planned: Some(Planned { entry, slot_name }), ..meal_dish(meal) };
            Some((e.date.clone(), slot.unwrap_or(usize::MAX), dish))
        })
        .collect();
    found.sort_by(|a, b| (&a.0, a.1).cmp(&(&b.0, b.1)));
    found.into_iter().map(|(.., dish)| dish).collect()
}

/// «Mi 30.12.»
pub fn short_day(date: &str) -> String {
    let mut parts = date.split('-').skip(1).map(|p| p.trim_start_matches('0'));
    match (parts.next(), parts.next()) {
        (Some(month), Some(day)) => format!("{} {day}.{month}.", weekday_short(weekday_index(date))),
        _ => String::new(),
    }
}

impl Origin {
    /// «Lasagne, Mi 30.12.»
    pub fn label(&self) -> String {
        match &self.date {
            Some(date) => format!("{}, {}", self.dish, short_day(date)),
            None => self.dish.clone(),
        }
    }
}
