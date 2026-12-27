//! Einkaufen (the shopping list): data model, quantities, departments, merging
//! and storage formats, without any user interface. Everything here is plain
//! Rust and tested with `cargo test`.

pub mod catalog;
mod catalog_english;
pub mod dishes;
pub mod edits;
pub mod ingredients;
pub mod merge;
pub mod model;
pub mod quantity;
pub mod regular;
pub mod storage;
pub mod take;
pub mod validation;
pub mod view;

pub use dishes::*;
pub use edits::*;
pub use merge::merge_lists;
pub use model::*;
pub use regular::*;
pub use spaces_core::links;
pub use take::*;
pub use validation::{ValidationIssue, ValidationResult, validate_list, validate_list_value};
pub use view::*;

use spaces_core::app::{DATA_REPO, OWNER};
use spaces_core::{English, SpaceApp, Words};

/// How this app keeps its shared spaces (crate spaces).
pub const SPACE_APP: SpaceApp = SpaceApp {
    title: "Einkaufen",
    storage_prefix: "einkaufen-app",
    repo_owner: OWNER,
    repo_name: DATA_REPO,
    data_dir: "shopping",
    local_choice: false,
    words: Words {
        space: "Liste",
        spaces: "Listen",
        of_space: "eurer Liste",
        content: "eure Liste",
        example: "Wocheneinkauf",
        this_space: "Diese Liste",
        a_new_space: "eine neue Liste",
        a_space: "einer Liste",
    },
    english: Some(English {
        title: "Shopping",
        words: Words {
            space: "list",
            spaces: "lists",
            of_space: "of the list",
            content: "the list",
            example: "Weekly shopping",
            this_space: "This list",
            a_new_space: "a new list",
            a_space: "a list",
        },
    }),
};
