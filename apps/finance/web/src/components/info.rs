//! What keeps the pages short: an info symbol that shows an explanation, and a
//! section that is folded until someone opens it.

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
    let is_mouse = |ev: &leptos::ev::PointerEvent| ev.pointer_type() == "mouse";
    view! {
        <button type="button" class="info" node_ref=button aria-label=format!("Erklärung: {about}")
            popovertarget=id.clone() popovertargetaction="show"
            on:click=move |_| place()
            on:pointerenter=move |ev| if is_mouse(&ev) {
                place();
                if let Some(bubble) = bubble.get_untracked() { show_popover(&bubble); }
            }
            on:pointerleave=move |ev| if is_mouse(&ev) && let Some(bubble) = bubble.get_untracked() {
                hide_popover(&bubble);
            }>
            "i"
        </button>
        // Inside a label, a tap on the text must not lead to the input.
        <span id=id popover="auto" class="info__text" node_ref=bubble on:click=|ev| ev.prevent_default()>
            {children()}
        </span>
    }
}

/// Folded details. `open` lives outside, so the section stays as it is when its content changes.
#[component]
pub fn More(
    title: &'static str,
    /// What is inside, in a few words, so nothing important is hidden.
    #[prop(into)]
    detail: Signal<String>,
    open: RwSignal<bool>,
    children: Children,
) -> impl IntoView {
    view! {
        <details class="more" prop:open=move || open.get()
            on:toggle=move |ev| open.set(event_target::<web_sys::Element>(&ev).has_attribute("open"))>
            <summary>
                <span class="more__title">{title}</span>
                <span class="more__detail">{move || detail.get()}</span>
            </summary>
            <div class="more__content">{children()}</div>
        </details>
    }
}
