//! Validation of user input. Every book passes through here before it is saved.

use spaces_core::lang::tr;
use spaces_core::trf;
use std::collections::HashSet;

use serde::de::DeserializeOwned;
use serde_json::Value;

use crate::dates::is_iso_date;
use crate::model::RecipeBook;
use crate::recipe_text::MAX_INGREDIENTS_LENGTH;

pub const MAX_NAME_LENGTH: usize = 100;
pub const MAX_SHORT_LENGTH: usize = 120;
pub const MAX_RECIPE_LENGTH: usize = 20_000;
pub const MAX_NOTE_LENGTH: usize = 1_000;
pub const MAX_RECIPES: usize = 2_000;

pub use recipes::photos::MAX_PAGE_PHOTOS;
pub use spaces_core::{ValidationIssue, is_hex_id, js_length};

/// A valid, normalized book (ids, names and tags trimmed), or everything that is wrong with it.
pub type ValidationResult = Result<RecipeBook, Vec<ValidationIssue>>;

#[derive(Default)]
pub(crate) struct Issues(pub(crate) Vec<ValidationIssue>);

impl Issues {
    pub(crate) fn add(&mut self, path: impl Into<String>, message: impl Into<String>) {
        self.0.push(ValidationIssue::new(path, message));
    }

    /// Trims the text and checks its length; returns the trimmed text.
    pub(crate) fn text(&mut self, path: String, value: &str, empty: &str, max: usize) -> String {
        let trimmed = value.trim();
        if trimmed.is_empty() {
            self.add(path, empty);
        } else if js_length(trimmed) > max {
            self.add(path, trf!("Höchstens {max} Zeichen", "At most {max} characters"));
        }
        trimmed.to_owned()
    }

    pub(crate) fn max_length(&mut self, path: String, value: &str, max: usize) {
        if js_length(value) > max {
            self.add(path, trf!("Höchstens {max} Zeichen", "At most {max} characters"));
        }
    }
}

pub(crate) fn join(prefix: &str, path: &str) -> String {
    match (prefix.is_empty(), path.is_empty()) {
        (true, _) => path.to_owned(),
        (false, true) => prefix.to_owned(),
        (false, false) => format!("{prefix}.{path}"),
    }
}

pub fn validate_book(book: &RecipeBook) -> ValidationResult {
    let mut issues = Issues::default();
    let normalized = check_book(book, "", &mut issues);
    if issues.0.is_empty() { Ok(normalized) } else { Err(issues.0) }
}

/// Reads and checks a book from raw JSON (a file, the browser storage, a decrypted space).
pub fn validate_book_value(value: Value) -> ValidationResult {
    let book: RecipeBook = deserialize(value, "").map_err(|issue| vec![issue])?;
    validate_book(&book)
}

/// Deserializes with the path of the first problem, e.g. `recipes.0.name`.
pub(crate) fn deserialize<T: DeserializeOwned>(value: Value, prefix: &str) -> Result<T, ValidationIssue> {
    serde_path_to_error::deserialize(value).map_err(|error| {
        use serde_path_to_error::Segment;
        let segments: Vec<String> = error
            .path()
            .iter()
            .filter_map(|segment| match segment {
                Segment::Seq { index } => Some(index.to_string()),
                Segment::Map { key } => Some(key.clone()),
                Segment::Enum { variant } => Some(variant.clone()),
                Segment::Unknown => None,
            })
            .collect();
        ValidationIssue::new(
            join(prefix, &segments.join(".")),
            trf!("Ungültiger Wert ({})", "Invalid value ({})", error.inner()),
        )
    })
}

/// Checks `book` with all paths below `prefix`; returns the normalized book.
pub(crate) fn check_book(book: &RecipeBook, prefix: &str, issues: &mut Issues) -> RecipeBook {
    let mut book = book.clone();
    if book.recipes.len() > MAX_RECIPES {
        issues.add(join(prefix, "recipes"), trf!("Höchstens {MAX_RECIPES} Rezepte", "At most {MAX_RECIPES} recipes"));
    }
    let mut ids = HashSet::new();
    for (i, recipe) in book.recipes.iter_mut().enumerate() {
        let path = |field: &str| join(prefix, &format!("recipes.{i}.{field}"));
        recipe.id = issues.text(path("id"), &recipe.id, tr("ID fehlt", "ID missing"), 64);
        if !ids.insert(recipe.id.clone()) {
            issues.add(path("id"), trf!("Doppelte ID \"{}\"", "Duplicate ID \"{}\"", recipe.id));
        }
        recipe.name = issues.text(path("name"), &recipe.name, tr("Name fehlt", "Name missing"), MAX_NAME_LENGTH);
        if recipe.tags.len() > 20 {
            issues.add(path("tags"), tr("Höchstens 20 Stichworte", "At most 20 tags"));
        }
        for (t, tag) in recipe.tags.iter_mut().enumerate() {
            *tag = issues.text(path(&format!("tags.{t}")), tag, tr("Stichwort fehlt", "Tag is missing"), 30);
        }
        issues.max_length(path("yields"), &recipe.yields, MAX_SHORT_LENGTH);
        issues.max_length(path("oven"), &recipe.oven, MAX_SHORT_LENGTH);
        issues.max_length(path("ingredients"), &recipe.ingredients, MAX_INGREDIENTS_LENGTH);
        issues.max_length(path("recipe"), &recipe.recipe, MAX_RECIPE_LENGTH);
        issues.max_length(path("note"), &recipe.note, MAX_NOTE_LENGTH);
        if recipe.photo_id.as_deref().is_some_and(|id| !is_hex_id(id)) {
            issues.add(path("photoId"), tr("Foto-ID ungültig", "Invalid photo ID"));
        }
        for (field, photos) in
            [("ingredientPhotos", &recipe.ingredient_photos), ("recipePhotos", &recipe.recipe_photos)]
        {
            if photos.len() > MAX_PAGE_PHOTOS {
                issues.add(path(field), trf!("Höchstens {MAX_PAGE_PHOTOS} Fotos", "At most {MAX_PAGE_PHOTOS} photos"));
            }
            if photos.iter().any(|id| !is_hex_id(id)) {
                issues.add(path(field), tr("Foto-ID ungültig", "Invalid photo ID"));
            }
        }
        if recipe.last_baked.as_deref().is_some_and(|d| !is_iso_date(d)) {
            issues.add(path("lastBaked"), tr("Datum ungültig", "Invalid date"));
        }
        if let Some(source) = &recipe.source
            && (!is_hex_id(&source.space_id) || !is_hex_id(&source.recipe_id) || source.version < 1)
        {
            issues.add(path("source"), tr("Herkunft ungültig", "Invalid origin"));
        }
        if let Some(published) = &recipe.published
            && (!is_hex_id(&published.recipe_id) || published.photo_id.as_deref().is_some_and(|id| !is_hex_id(id)))
        {
            issues.add(path("published"), tr("Veröffentlichung ungültig", "Invalid publication"));
        }
    }
    book
}
