//! How the running app was opened: installed on its own it stays by itself;
//! from the hub or in the browser it also leads to the other apps.

use crate::browser::{get, window};

/// Set by the hub in this tab: the pages send no referrer, so this is how an
/// app knows that it was opened from the hub.
const FROM_HUB: &str = "spaces.fromHub";

/// For the hub: marks this tab as having shown it.
pub fn mark_hub_shown() {
    if let Ok(Some(storage)) = window().session_storage() {
        let _ = storage.set_item(FROM_HUB, "1");
    }
}

fn from_hub() -> bool {
    window().session_storage().ok().flatten().is_some_and(|s| s.get_item(FROM_HUB).ok().flatten().is_some())
}

/// Whether the page runs as an installed app, without the browser around it.
fn is_installed() -> bool {
    let standalone = window().match_media("(display-mode: standalone)").ok().flatten().is_some_and(|q| q.matches());
    // Older iPhones only know this one.
    standalone || get(&window().navigator(), "standalone").as_bool() == Some(true)
}

/// This app alone was put on the Home Screen: nothing in it leads to another app.
pub fn is_alone() -> bool {
    is_installed() && !from_hub()
}
