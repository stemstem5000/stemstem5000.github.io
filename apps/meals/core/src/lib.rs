//! Kochen (the meal plan): data model, suggestion, merging and storage formats, without any user interface.
//! Everything here is plain Rust and tested with `cargo test`.

pub mod category;
pub mod dish_emoji;
pub mod edits;
pub mod examples;
pub mod format;
pub use recipes::recipe_text;
pub use spaces_core::links;
pub mod labels;
pub mod merge;
pub mod model;
pub mod storage;
pub mod suggest;
pub mod validation;

pub use category::{CATEGORIES, Category, guess_category};
pub use edits::*;
pub use examples::create_example_plan;
pub use merge::{merge_plans, remove_dangling_references};
pub use model::*;
pub use spaces_core::dates::{self, IsoDate};
pub use suggest::{
    MealStatus, meal_status, meal_statuses, plan_dates, rank_meals, reroll_slot, rules_for_date, suggest_plan,
};
pub use validation::{ValidationIssue, ValidationResult, validate_meal_plan, validate_meal_plan_value};

use spaces_core::app::{DATA_REPO, OWNER};
use spaces_core::{English, SpaceApp, Words};

/// How this app keeps its shared spaces (crate spaces).
pub const SPACE_APP: SpaceApp = SpaceApp {
    title: "Kochen",
    storage_prefix: "meal-plan-app",
    repo_owner: OWNER,
    repo_name: DATA_REPO,
    data_dir: "meals",
    local_choice: false,
    words: Words {
        space: "Haushalt",
        spaces: "Haushalte",
        of_space: "eures Haushalts",
        content: "euren Plan",
        example: "Anna und Ben",
        this_space: "Dieser Haushalt",
        a_new_space: "einen neuen Haushalt",
        a_space: "einem Haushalt",
    },
    english: Some(English {
        title: "Cooking",
        words: Words {
            space: "household",
            spaces: "households",
            of_space: "of the household",
            content: "the plan",
            example: "Anna and Ben",
            this_space: "This household",
            a_new_space: "a new household",
            a_space: "a household",
        },
    }),
};
