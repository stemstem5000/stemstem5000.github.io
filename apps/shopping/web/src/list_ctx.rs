//! What every part of the editor shares, whichever mode the list is kept in:
//! the list being edited, its validation and the «step finished» signal.

use einkaufen_core::{ShoppingList, ValidationIssue, ValidationResult};
use leptos::prelude::*;

#[derive(Clone, Copy)]
pub struct ListCtx {
    /// The draft of the open list; changing it is editing.
    pub list: RwSignal<ShoppingList>,
    pub validation: Memo<ValidationResult>,
    /// A step of editing is finished, e.g. a dialog was closed: the online mode
    /// then saves soon instead of waiting for the edits to rest. In both modes
    /// it ends what one «undo» takes back.
    step_done: Option<Callback<()>>,
}

impl ListCtx {
    pub fn new(
        list: RwSignal<ShoppingList>,
        validation: Memo<ValidationResult>,
        step_done: Option<Callback<()>>,
    ) -> Self {
        ListCtx { list, validation, step_done }
    }

    pub fn edit(&self, change: impl FnOnce(&mut ShoppingList)) {
        self.list.update(change);
    }

    /// An edit that is a finished step of its own (a click, not typing).
    pub fn edit_step(&self, change: impl FnOnce(&mut ShoppingList)) {
        self.edit(change);
        self.step_done();
    }

    pub fn step_done(&self) {
        if let Some(callback) = self.step_done {
            callback.run(());
        }
    }

    pub fn issues(&self) -> Vec<ValidationIssue> {
        self.validation.with(|v| v.as_ref().err().cloned().unwrap_or_default())
    }
}

pub fn use_list() -> ListCtx {
    expect_context::<ListCtx>()
}
