//! Where lists are kept: a local file with versions, or a shared, encrypted
//! space in the data repository (crate `spaces-core`).

pub mod document;

pub use spaces_core::Error;

use serde_json::Value;
use spaces_core::{SpaceDocument, ValidationIssue};

use crate::model::ShoppingList;
use crate::validation::{validate_list, validate_list_value};

impl SpaceDocument for ShoppingList {
    const FILE_FORMAT: &'static str = "shopping-space";
    const CONTENT_KEY: &'static str = "list";

    fn validate(value: Value) -> Result<Self, Vec<ValidationIssue>> {
        validate_list_value(value)
    }

    fn merge(base: &Self, mine: &Self, theirs: &Self) -> Self {
        crate::merge::merge_lists(base, mine, theirs)
    }

    fn check(&self) -> Result<Self, Vec<ValidationIssue>> {
        validate_list(self)
    }
}
