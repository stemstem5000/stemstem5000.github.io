//! What every part of the editor shares, whichever mode the book is kept in:
//! the book being edited, its validation and today.

use backen_core::{IsoDate, RecipeBook, ValidationIssue, ValidationResult};
use leptos::prelude::*;

#[derive(Clone, Copy)]
pub struct BookCtx {
    /// The draft of the open book; changing it is editing.
    pub book: RwSignal<RecipeBook>,
    pub validation: Memo<ValidationResult>,
    pub today: RwSignal<IsoDate>,
}

impl BookCtx {
    pub fn new(
        book: RwSignal<RecipeBook>,
        validation: Memo<ValidationResult>,
        today: RwSignal<IsoDate>,
    ) -> Self {
        BookCtx { book, validation, today }
    }

    pub fn edit(&self, change: impl FnOnce(&mut RecipeBook)) {
        self.book.update(change);
    }

    pub fn is_valid_untracked(&self) -> bool {
        self.validation.with_untracked(Result::is_ok)
    }

    pub fn issues(&self) -> Vec<ValidationIssue> {
        self.validation.with(|v| v.as_ref().err().cloned().unwrap_or_default())
    }
}

pub fn use_book() -> BookCtx {
    expect_context::<BookCtx>()
}
