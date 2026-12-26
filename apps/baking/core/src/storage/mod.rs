//! Where books are kept: a local file with versions, or a shared, encrypted
//! space in the data repository (crate `spaces-core`), plus photos.

pub mod document;
pub mod photos;
pub mod public;

pub use spaces_core::{Crypto, DataStore, Error};
pub use spaces_core::{crypto, encoding, store};

use serde_json::Value;
use spaces_core::{SpaceDocument, ValidationIssue};

use crate::model::RecipeBook;
use crate::validation::{validate_book, validate_book_value};

impl SpaceDocument for RecipeBook {
    const FILE_FORMAT: &'static str = "baking-space";
    const CONTENT_KEY: &'static str = "book";

    fn validate(value: Value) -> Result<Self, Vec<ValidationIssue>> {
        validate_book_value(value)
    }

    fn merge(base: &Self, mine: &Self, theirs: &Self) -> Self {
        crate::merge::merge_books(base, mine, theirs)
    }

    fn separate_new_ids(base: &Self, mine: &Self, theirs: &Self) -> Self {
        crate::merge::separate_new_ids(base, mine, theirs)
    }

    fn check(&self) -> Result<Self, Vec<ValidationIssue>> {
        validate_book(self)
    }
}
