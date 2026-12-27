//! Older files have the space's name in plain text next to the encrypted
//! content (`name`), readable for everyone with a token. Only the encrypted
//! one counts. The next save leaves the plain one out, or the admin area takes
//! it out ([`remove_plain_name`]); it stays in the history.

use serde_json::Value;

use crate::Error;
use crate::space::space_path;
use crate::store::{DataStore, RemoteFile};

/// How the commit of [`remove_plain_name`] ends.
pub(crate) const REMOVED_TITLE: &str = ": lesbarer Name entfernt";

/// Whether a space's file, of any app, has its name in plain text.
pub fn has_plain_name(text: &str) -> bool {
    serde_json::from_str::<Value>(text).is_ok_and(|raw| raw.get("name").is_some())
}

/// Takes the name in plain text out of `file`, without touching the encrypted
/// content. `Error::Conflict` if someone saved meanwhile.
pub async fn remove_plain_name(store: &impl DataStore, space_id: &str, file: &RemoteFile) -> Result<(), Error> {
    let Ok(mut raw) = serde_json::from_str::<Value>(&file.text) else { return Ok(()) };
    if raw.as_object_mut().and_then(|fields| fields.remove("name")).is_none() {
        return Ok(());
    }
    let text = format!("{}\n", serde_json::to_string_pretty(&raw).expect("files serialize"));
    let message = format!("Bereich {space_id}{REMOVED_TITLE}");
    store.write(&space_path(space_id), &text, Some(&file.sha), &message).await.map(|_| ())
}

/// Whether a commit with this title is from [`remove_plain_name`]: it was no save.
pub fn only_removed_name(title: &str) -> bool {
    title.ends_with(REMOVED_TITLE)
}
