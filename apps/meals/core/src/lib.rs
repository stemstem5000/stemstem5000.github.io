//! Mahlzeitenplan: data model, suggestion, merging and storage formats, without any user interface.
//! Everything here is plain Rust and tested with `cargo test`.

pub mod dates;
pub mod dish_emoji;
pub mod edits;
pub mod examples;
pub mod format;
pub use spaces_core::links;
pub mod labels;
pub mod merge;
pub mod model;
pub mod recipe_text;
pub mod storage;
pub mod suggest;
pub mod validation;

pub use dates::IsoDate;
pub use edits::*;
pub use examples::create_example_plan;
pub use merge::{merge_plans, remove_dangling_references};
pub use model::*;
pub use suggest::{
    MealStatus, meal_status, meal_statuses, plan_dates, rank_meals, reroll_slot, rules_for_date, suggest_plan,
};
pub use validation::{ValidationIssue, ValidationResult, validate_meal_plan, validate_meal_plan_value};

use spaces_core::{SpaceApp, Words};

/// How this app keeps its shared spaces (crate spaces).
pub const SPACE_APP: SpaceApp = SpaceApp {
    title: "Mahlzeitenplan",
    storage_prefix: "meal-plan-app",
    repo_owner: "stemstem5000",
    repo_name: "app-data",
    data_dir: "meals",
    registry_format: crate::storage::REGISTRY_FORMAT,
    admin_key: ("2NmzGh9nMk8sJcW8bzJ69SrQqWL13Xv4eucPrsJll80", "TJVpRU0DTXWoOPvLSIJHVUKooGYolEmKEr0XS6eDZrc"),
    words: Words {
        space: "Haushalt",
        spaces: "Haushalte",
        of_space: "eures Haushalts",
        content: "euren Plan",
        example: "WG Bern",
        this_space: "Dieser Haushalt",
        a_new_space: "einen neuen Haushalt",
        a_space: "einem Haushalt",
    },
};
