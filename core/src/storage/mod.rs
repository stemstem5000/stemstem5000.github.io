//! Where plans are kept: a local file with versions, or a shared, encrypted
//! household in the data repository (crate `spaces-core`), plus photos and
//! published recipes.

pub mod photos;
pub mod plan_document;
pub mod public_recipes;

pub use spaces_core::space as household;
pub use spaces_core::{Crypto, DataStore, DirEntry, Error, KdfParams, MemoryStore, RemoteFile};
pub use spaces_core::{crypto, encoding, registry, store};

use serde_json::Value;
use spaces_core::{SpaceDocument, ValidationIssue};

use crate::model::MealPlan;
use crate::validation::{validate_meal_plan, validate_meal_plan_value};

/// The format of the registry of households; the admin signs it with this name.
pub const REGISTRY_FORMAT: &str = "meal-plan-registry";

/// A household's plan is a space: same file format as before the code moved to `spaces-core`.
impl SpaceDocument for MealPlan {
    const FILE_FORMAT: &'static str = "meal-plan-household";
    const CONTENT_KEY: &'static str = "plan";

    fn validate(value: Value) -> Result<Self, Vec<ValidationIssue>> {
        validate_meal_plan_value(value)
    }

    fn merge(base: &Self, mine: &Self, theirs: &Self) -> Self {
        crate::merge::merge_plans(base, mine, theirs)
    }

    fn check(&self) -> Result<Self, Vec<ValidationIssue>> {
        validate_meal_plan(self)
    }
}
