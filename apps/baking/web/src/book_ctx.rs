//! What every part of the editor shares, whichever mode the book is kept in:
//! the book being edited, its validation, today, and the «step finished» signal.

use backen_core::{IsoDate, RecipeBook, ValidationIssue, ValidationResult};
use leptos::prelude::*;

#[derive(Clone, Copy)]
pub struct BookCtx {
    /// The draft of the open book; changing it is editing.
    pub book: RwSignal<RecipeBook>,
    pub validation: Memo<ValidationResult>,
    pub today: RwSignal<IsoDate>,
    /// A step of editing is finished, e.g. a dialog was closed: the online mode
    /// then saves soon instead of waiting for the edits to rest. The file mode
    /// saves by hand and ignores it.
    step_done: Option<Callback<()>>,
}

impl BookCtx {
    pub fn new(
        book: RwSignal<RecipeBook>,
        validation: Memo<ValidationResult>,
        today: RwSignal<IsoDate>,
        step_done: Option<Callback<()>>,
    ) -> Self {
        BookCtx { book, validation, today, step_done }
    }

    pub fn edit(&self, change: impl FnOnce(&mut RecipeBook)) {
        self.book.update(change);
    }

    /// An edit that is a finished step of its own (a click, not typing).
    pub fn edit_step(&self, change: impl FnOnce(&mut RecipeBook)) {
        self.edit(change);
        self.step_done();
    }

    pub fn step_done(&self) {
        if let Some(callback) = self.step_done {
            callback.run(());
        }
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
