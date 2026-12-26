//! Safety net in the browser's local storage: the open document and the
//! unsaved draft survive a reload or a closed tab, even before the file is saved.
//! The data stays on this device.

use finanzapp_core::FinancialPlan;
use finanzapp_core::storage::{PlanDocument, latest_revision, migrate_plan, parse_document, serialize_document};
use serde::{Deserialize, Serialize};

use crate::browser::{now_iso, window};

/// Separate from the TypeScript app, which may run on the same origin (GitHub Pages).
const STORAGE_KEY: &str = "finanzapp:working-copy";

#[derive(Clone, Debug)]
pub struct WorkingCopy {
    pub document: PlanDocument,
    pub draft: FinancialPlan,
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

fn storage() -> Option<web_sys::Storage> {
    window().local_storage().ok().flatten()
}

pub fn store_working_copy(document: &PlanDocument, draft: &FinancialPlan, file_name: &str, saved_to_file: bool) {
    let stored = StoredWorkingCopy {
        document: serialize_document(document),
        // An unfinished amount (NaN) becomes null and reads back as unfinished.
        draft: serde_json::to_value(draft).unwrap_or_default(),
        file_name: file_name.to_owned(),
        saved_to_file,
    };
    if let (Some(storage), Ok(json)) = (storage(), serde_json::to_string(&stored)) {
        // Storage full or disabled: the file remains the source of truth.
        let _ = storage.set_item(STORAGE_KEY, &json);
    }
}

/// Loads the working copy; anything inconsistent is ignored rather than trusted.
pub fn load_working_copy() -> Option<WorkingCopy> {
    let raw = storage()?.get_item(STORAGE_KEY).ok()??;
    let stored: StoredWorkingCopy = serde_json::from_str(&raw).ok()?;
    let document = parse_document(&stored.document, &stored.file_name, &now_iso()).ok()?;
    let draft = migrate_plan(stored.draft);
    let draft = match finanzapp_core::validate_plan_value(draft.clone()) {
        Ok(plan) => plan,
        // An invalid draft (e.g. an empty field while typing) is still worth keeping.
        Err(_) => serde_json::from_value(draft).unwrap_or_else(|_| latest_revision(&document).plan.clone()),
    };
    Some(WorkingCopy { document, draft, file_name: stored.file_name, saved_to_file: stored.saved_to_file })
}

pub fn clear_working_copy() {
    if let Some(storage) = storage() {
        let _ = storage.remove_item(STORAGE_KEY);
    }
}
