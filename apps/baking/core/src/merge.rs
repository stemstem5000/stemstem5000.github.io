//! Combines two people's changes to the same book (three-way merge).
//! `base` is the state both started from. Recipes are merged field by field
//! (one person edits the ingredients, the other adds a photo: both stay); if
//! both changed the same field, `mine` wins.
//!
//! New recipes have random ids. Until December 2026 they were counted
//! (`recipe-7`), so two devices adding one at the same time picked the same id.
//! For those my new ones whose id the other side used for something else get
//! the next free number before merging: both are kept.

use std::collections::HashSet;

use spaces_core::merge::{merge_keyed, pick_fields};

use crate::model::RecipeBook;

pub(crate) fn separate_new_ids(base: &RecipeBook, mine: &RecipeBook, theirs: &RecipeBook) -> RecipeBook {
    let mut used: HashSet<String> =
        [base, mine, theirs].iter().flat_map(|b| b.recipes.iter().map(|r| r.id.clone())).collect();
    let mut result = mine.clone();
    for recipe in &mut result.recipes {
        let clash = theirs.recipe(&recipe.id);
        if base.recipe(&recipe.id).is_none() && clash.is_some_and(|t| t != recipe) {
            let id = (1..).map(|n| format!("recipe-{n}")).find(|id| !used.contains(id)).expect("endless ids");
            used.insert(id.clone());
            recipe.id = id;
        }
    }
    result
}

pub fn merge_books(base: &RecipeBook, mine: &RecipeBook, theirs: &RecipeBook) -> RecipeBook {
    let mine = &separate_new_ids(base, mine, theirs);
    RecipeBook { recipes: merge_keyed(&base.recipes, &mine.recipes, &theirs.recipes, |r| r.id.clone(), pick_fields) }
}
