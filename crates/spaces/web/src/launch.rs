//! How the running app was opened: installed on its own it stays by itself;
//! from the hub or in the browser it also leads to the other apps.

use wasm_bindgen::prelude::*;

use crate::browser::{get, window};

/// Set by the hub in this tab: the pages send no referrer, so this is how an
/// app knows that it was opened from the hub. Holds the key of the hub's entry
/// in the browser's list of visited pages, or "1" where there is no such list.
const FROM_HUB: &str = "spaces.fromHub";

/// For the hub: marks this tab as having shown it, and where. To be called
/// each time the page is shown, also when the browser brings it back.
pub fn mark_hub_shown() {
    if let Ok(Some(storage)) = window().session_storage() {
        let key = navigation().and_then(|n| n.current_entry()).map(|entry| entry.key());
        let _ = storage.set_item(FROM_HUB, key.as_deref().unwrap_or("1"));
    }
}

/// The mark left by the hub, if this tab has shown it.
fn hub_mark() -> Option<String> {
    window().session_storage().ok().flatten()?.get_item(FROM_HUB).ok().flatten()
}

/// Whether the page runs as an installed app, without the browser around it.
fn is_installed() -> bool {
    let standalone = window().match_media("(display-mode: standalone)").ok().flatten().is_some_and(|q| q.matches());
    // Older iPhones only know this one.
    standalone || get(&window().navigator(), "standalone").as_bool() == Some(true)
}

/// This app alone was put on the Home Screen: nothing in it leads to another app.
pub fn is_alone() -> bool {
    is_installed() && hub_mark().is_none()
}

// The browser's list of visited pages. Older browsers do not have it.
#[wasm_bindgen]
extern "C" {
    type Navigation;
    #[wasm_bindgen(method)]
    fn entries(this: &Navigation) -> js_sys::Array;
    #[wasm_bindgen(method, getter, js_name = currentEntry)]
    fn current_entry(this: &Navigation) -> Option<Entry>;

    type Entry;
    #[wasm_bindgen(method, getter)]
    fn key(this: &Entry) -> String;
    #[wasm_bindgen(method, getter)]
    fn index(this: &Entry) -> i32;
}

fn navigation() -> Option<Navigation> {
    let navigation = get(&window(), "navigation");
    (!navigation.is_undefined() && !navigation.is_null()).then(|| navigation.unchecked_into())
}

/// How many steps back the hub was last shown in this tab, if it was. By its
/// key: without a referrer, the browser does not tell the address of other pages.
fn steps_to_hub() -> Option<i32> {
    let hub = hub_mark()?;
    let navigation = navigation()?;
    let here = navigation.current_entry()?.index();
    navigation
        .entries()
        .iter()
        .map(|entry| entry.unchecked_into::<Entry>())
        .find(|entry| entry.key() == hub)
        .map(|entry| here - entry.index())
        .filter(|steps| *steps > 0)
}

/// Leaves the app like going to the Home Screen: back to the hub this tab
/// came from, else the hub takes the app's place. Either way the browser's
/// back button does not lead into the app again.
pub fn go_to_hub() {
    let went_back =
        steps_to_hub().is_some_and(|steps| window().history().is_ok_and(|h| h.go_with_delta(-steps).is_ok()));
    if !went_back {
        switch_to("/");
    }
}

/// Opens another app in place of this one, so that back leads to the hub.
pub fn switch_to(url: &str) {
    let _ = window().location().replace(url);
}
