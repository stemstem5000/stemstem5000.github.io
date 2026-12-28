//! An info symbol that shows an explanation, so the pages stay short.

use spaces_core::trf;
use std::sync::atomic::{AtomicU32, Ordering};

use leptos::prelude::*;

use crate::browser::{hide_popover, place_popover, show_popover};

static NEXT_ID: AtomicU32 = AtomicU32::new(0);

/// A small «i». The text opens on a tap or click, and under the mouse. The browser's
/// popover closes it on a tap elsewhere and with Escape, and keeps it above everything.
#[component]
pub fn Info(
    /// What is explained, for screen readers.
    #[prop(into)]
    about: String,
    /// What to tap instead of the «i», with the class of its button.
    #[prop(optional, into)]
    instead: Option<(String, AnyView)>,
    children: Children,
) -> impl IntoView {
    let id = format!("info-{}", NEXT_ID.fetch_add(1, Ordering::Relaxed));
    let button = NodeRef::<leptos::html::Button>::new();
    let bubble = NodeRef::<leptos::html::Span>::new();
    let place = move || {
        if let (Some(button), Some(bubble)) = (button.get_untracked(), bubble.get_untracked()) {
            place_popover(&button, &bubble);
        }
    };
    let (class, sign) = instead.unwrap_or_else(|| ("info".to_owned(), "i".into_any()));
    let is_mouse = |ev: &leptos::ev::PointerEvent| ev.pointer_type() == "mouse";
    view! {
        <button type="button" class=class node_ref=button aria-label=trf!("Erklärung: {about}", "Explanation: {about}")
            popovertarget=id.clone() popovertargetaction="show"
            on:click=move |_| place()
            on:pointerenter=move |ev| if is_mouse(&ev) {
                place();
                if let Some(bubble) = bubble.get_untracked() { show_popover(&bubble); }
            }
            on:pointerleave=move |ev| if is_mouse(&ev) && let Some(bubble) = bubble.get_untracked() {
                hide_popover(&bubble);
            }>
            {sign}
        </button>
        // Inside a label, a tap on the text must not lead to the input.
        <span id=id popover="auto" class="info__text" node_ref=bubble on:click=|ev| ev.prevent_default()>
            {children()}
        </span>
    }
}
