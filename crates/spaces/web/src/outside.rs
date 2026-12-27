//! Taps next to something: on a phone nothing says that the finger left it, as a mouse does.

use leptos::prelude::*;
use wasm_bindgen::JsCast;
use web_sys::Node;

/// Forgets what is shown (the year or slice under the pointer) with a tap or click outside of `element`.
pub fn forget_on_tap_outside(shown: RwSignal<Option<usize>>, element: impl Fn() -> Option<Node> + 'static) {
    let listener = window_event_listener_untyped("pointerdown", move |ev| {
        if shown.try_get_untracked().flatten().is_none() {
            return;
        }
        let target = ev.target().and_then(|t| t.dyn_into::<Node>().ok());
        if !element().is_some_and(|e| e.contains(target.as_ref())) {
            shown.set(None);
        }
    });
    on_cleanup(move || listener.remove());
}
