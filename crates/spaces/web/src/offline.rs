//! Where a device keeps the encrypted copy of each space (see
//! `spaces_core::offline`): IndexedDB, one database for all apps, under the
//! app's storage prefix and the space's id.

use spaces_core::offline::OfflineCopy;

use crate::config::app;
use crate::idb::KeyValueDb;

fn copies() -> KeyValueDb {
    KeyValueDb { name: "spaces-offline", store: "copies", key_path: None }
}

fn key(space_id: &str) -> String {
    app().key(space_id)
}

pub async fn load_copy(space_id: &str) -> Option<OfflineCopy> {
    let text = copies().get(&key(space_id)).await.ok()?.as_string()?;
    serde_json::from_str(&text).ok()
}

/// Whether the copy under this key, of any app, has changes that were not sent yet.
pub(crate) async fn has_unsent(key: &str) -> bool {
    let text = copies().get(key).await.ok().and_then(|v| v.as_string());
    text.and_then(|t| serde_json::from_str::<OfflineCopy>(&t).ok()).is_some_and(|c| c.draft.is_some())
}

/// Without IndexedDB the app still works, only not without a connection.
pub async fn store_copy(space_id: &str, copy: &OfflineCopy) {
    let text = serde_json::to_string(copy).expect("copies serialize");
    let _ = copies().put(&key(space_id), &text.into()).await;
}

pub async fn clear_copy(space_id: &str) {
    let _ = copies().delete(&key(space_id)).await;
}

/// Whether the browser believes it is online. A hint only: «online» can still mean no way through.
pub fn browser_online() -> bool {
    crate::browser::window().navigator().on_line()
}
