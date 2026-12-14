//! Safety net in the browser's local storage: the open document and the
//! unsaved draft survive a reload or a closed tab, even before the file is saved.
//! The data stays on this device.

use budget_core::storage::{BudgetDocument, latest_revision, parse_document, serialize_document};
use budget_core::{Budget, validate_budget_value};
use serde::{Deserialize, Serialize};

use crate::browser::{load_setting, remove_setting, store_setting};

/// Separate from the TypeScript app, which may run on the same origin (GitHub Pages).
const STORAGE_KEY: &str = "budget-app:working-copy";

#[derive(Clone, Debug)]
pub struct WorkingCopy {
    pub document: BudgetDocument,
    pub draft: Budget,
    pub file_name: String,
    /// False if the document holds versions that were not written to a file yet.
    pub saved_to_file: bool,
}

#[derive(Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct StoredWorkingCopy {
    document: String,
    draft: serde_json::Value,
    file_name: String,
    saved_to_file: bool,
}

pub fn store_working_copy(document: &BudgetDocument, draft: &Budget, file_name: &str, saved_to_file: bool) {
    let stored = StoredWorkingCopy {
        document: serialize_document(document),
        // An unfinished amount (NaN) becomes null and reads back as unfinished.
        draft: serde_json::to_value(draft).unwrap_or_default(),
        file_name: file_name.to_owned(),
        saved_to_file,
    };
    if let Ok(json) = serde_json::to_string(&stored) {
        // Storage full or disabled: the file remains the source of truth.
        store_setting(STORAGE_KEY, &json);
    }
}

/// Loads the working copy; anything inconsistent is ignored rather than trusted.
pub fn load_working_copy() -> Option<WorkingCopy> {
    let stored: StoredWorkingCopy = serde_json::from_str(&load_setting(STORAGE_KEY)?).ok()?;
    let document = parse_document(&stored.document).ok()?;
    let draft = match validate_budget_value(stored.draft.clone()) {
        Ok(budget) => budget,
        // An invalid draft (e.g. an empty name while typing) is still worth keeping.
        Err(_) => serde_json::from_value(stored.draft).unwrap_or_else(|_| latest_revision(&document).budget.clone()),
    };
    Some(WorkingCopy { document, draft, file_name: stored.file_name, saved_to_file: stored.saved_to_file })
}

pub fn clear_working_copy() {
    remove_setting(STORAGE_KEY);
}
