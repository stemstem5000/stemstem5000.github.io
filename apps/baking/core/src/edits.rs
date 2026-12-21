//! Edit operations on a recipe book.

use std::collections::HashSet;

use crate::model::{Category, Recipe, RecipeBook, RecipeSource, SharedRecipe};

pub fn create_empty_book() -> RecipeBook {
    RecipeBook::default()
}

/// A fresh id `recipe-N` that is not used in the book. Two devices adding one
/// at the same time pick the same id; merging gives one of them a new one.
pub fn next_id(book: &RecipeBook) -> String {
    let ids: HashSet<&str> = book.recipes.iter().map(|r| r.id.as_str()).collect();
    (1..).map(|n| format!("recipe-{n}")).find(|id| !ids.contains(id.as_str())).expect("endless ids")
}

pub fn create_recipe(book: &RecipeBook, name: &str, category: Category) -> Recipe {
    Recipe {
        id: next_id(book),
        name: name.to_owned(),
        category,
        tags: vec![],
        yields: String::new(),
        oven: String::new(),
        ingredients: String::new(),
        recipe: String::new(),
        note: String::new(),
        photo_id: None,
        ingredient_photos: vec![],
        recipe_photos: vec![],
        favorite: false,
        dropped: false,
        last_baked: None,
        source: None,
        published: None,
    }
}

pub fn add_recipe(book: &mut RecipeBook, name: &str, category: Category) -> String {
    let recipe = create_recipe(book, name, category);
    let id = recipe.id.clone();
    book.recipes.push(recipe);
    id
}

pub fn update_recipe(book: &mut RecipeBook, id: &str, change: impl FnOnce(&mut Recipe)) {
    if let Some(recipe) = book.recipes.iter_mut().find(|r| r.id == id) {
        change(recipe);
    }
}

pub fn remove_recipe(book: &mut RecipeBook, id: &str) {
    book.recipes.retain(|r| r.id != id);
}

/// Splits a comma-separated input into clean, unique tags.
pub fn parse_tags(input: &str) -> Vec<String> {
    let mut tags: Vec<String> = Vec::new();
    for tag in input.split(',').map(str::trim).filter(|t| !t.is_empty()) {
        if !tags.iter().any(|t| t == tag) {
            tags.push(tag.to_owned());
        }
    }
    tags
}

// Recipes of other books

/// Copies the parts of a recipe that a taken-over recipe determines.
fn apply_shared_fields(recipe: &mut Recipe, shared: &SharedRecipe) {
    recipe.name = shared.name.clone();
    recipe.category = shared.category;
    recipe.tags = shared.tags.clone();
    recipe.yields = shared.yields.clone();
    recipe.oven = shared.oven.clone();
    recipe.ingredients = shared.ingredients.clone();
    recipe.recipe = shared.recipe.clone();
    recipe.photo_id = shared.photo_id.clone();
    recipe.ingredient_photos = shared.ingredient_photos.clone();
    recipe.recipe_photos = shared.recipe_photos.clone();
}

/// The recipe that was taken over from this published one, if any.
pub fn imported_recipe<'a>(book: &'a RecipeBook, space_id: &str, recipe_id: &str) -> Option<&'a Recipe> {
    book.recipes.iter().find(|r| r.source.as_ref().is_some_and(|s| s.space_id == space_id && s.recipe_id == recipe_id))
}

/// Gives a published recipe the star, which takes it into the book, and returns its id. It stays linked: new versions
/// arrive by themselves and it cannot be changed here. `copy` makes an independent recipe instead.
pub fn import_recipe(book: &mut RecipeBook, shared: &SharedRecipe, copy: bool) -> String {
    if !copy && let Some(existing) = imported_recipe(book, &shared.space_id, &shared.recipe_id) {
        let id = existing.id.clone();
        update_recipe(book, &id, |r| r.set_favorite(true));
        return id;
    }
    let mut recipe = create_recipe(book, &shared.name, shared.category);
    apply_shared_fields(&mut recipe, shared);
    recipe.source = (!copy).then(|| RecipeSource {
        space_id: shared.space_id.clone(),
        recipe_id: shared.recipe_id.clone(),
        version: shared.version,
    });
    let id = recipe.id.clone();
    book.recipes.push(recipe);
    id
}

/// Turns a taken-over recipe into this book's own, which can be changed and no longer follows the original.
pub fn detach_recipe(book: &mut RecipeBook, id: &str) {
    update_recipe(book, id, |r| {
        r.favorite = r.is_favorite();
        r.dropped = false;
        r.source = None;
    });
}

/// Brings taken-over recipes up to the newest published version; favourite, note and
/// «zuletzt gebacken» stay. Returns true if anything changed.
pub fn apply_recipe_updates(book: &mut RecipeBook, published: &[SharedRecipe]) -> bool {
    let mut changed = false;
    for recipe in &mut book.recipes {
        let Some(source) = recipe.source.clone() else { continue };
        let Some(shared) = published.iter().find(|r| r.space_id == source.space_id && r.recipe_id == source.recipe_id)
        else {
            continue;
        };
        if shared.version <= source.version {
            continue;
        }
        apply_shared_fields(recipe, shared);
        recipe.source = Some(RecipeSource { version: shared.version, ..source });
        changed = true;
    }
    changed
}

/// True if the recipe differs from what was published last time.
pub fn changed_since_published(recipe: &Recipe, shared: &SharedRecipe) -> bool {
    recipe.name.trim() != shared.name
        || recipe.category != shared.category
        || recipe.tags != shared.tags
        || recipe.yields != shared.yields
        || recipe.oven != shared.oven
        || recipe.ingredients != shared.ingredients
        || recipe.recipe != shared.recipe
        || recipe.published.as_ref().is_none_or(|p| {
            recipe.photo_id != p.photo_id
                || recipe.ingredient_photos != p.ingredient_photos
                || recipe.recipe_photos != p.recipe_photos
        })
}
