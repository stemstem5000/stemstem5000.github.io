//! Backen (the baking recipes): data model, merging and storage formats, without any user interface.
//! Everything here is plain Rust and tested with `cargo test`.
//!
//! Built like Kochen (`apps/meals`), without plan and suggestions: baking is not
//! every day, the app only collects recipes.

pub mod edits;
pub mod emoji;
pub mod examples;
pub mod format;
pub use recipes::recipe_text;
pub use spaces_core::links;
pub mod merge;
pub mod model;
pub mod storage;
pub mod validation;

pub use edits::*;
pub use examples::create_example_book;
pub use merge::merge_books;
pub use model::*;
pub use spaces_core::dates::{self, IsoDate};
pub use validation::{ValidationIssue, ValidationResult, validate_book, validate_book_value};

use spaces_core::app::{DATA_REPO, OWNER};
use spaces_core::{English, SpaceApp, Words};

/// How this app keeps its shared spaces (crate spaces).
pub const SPACE_APP: SpaceApp = SpaceApp {
    title: "Backen",
    storage_prefix: "backen-app",
    repo_owner: OWNER,
    repo_name: DATA_REPO,
    data_dir: "baking",
    local_choice: false,
    words: Words {
        space: "Rezeptbuch",
        spaces: "Rezeptbücher",
        of_space: "eures Rezeptbuchs",
        content: "eure Rezepte",
        example: "Familienrezepte",
        this_space: "Dieses Rezeptbuch",
        a_new_space: "ein neues Rezeptbuch",
        a_space: "einem Rezeptbuch",
    },
    english: Some(English {
        title: "Baking",
        words: Words {
            space: "recipe book",
            spaces: "recipe books",
            of_space: "of the recipe book",
            content: "the recipes",
            example: "Family recipes",
            this_space: "This recipe book",
            a_new_space: "a new recipe book",
            a_space: "a recipe book",
        },
    }),
};
