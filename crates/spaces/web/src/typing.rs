//! What tells the editor when to save, the same for all apps, so none has to say
//! when a step is finished: text is not worth saving in the middle of typing, and
//! going to another tab ends what was being done.

use leptos::prelude::*;
use wasm_bindgen::JsCast;
use web_sys::{Element, EventTarget};

/// True from the first letter typed until the text fields are left, or Enter,
/// Escape or a click elsewhere ends it. Going on to the next field is still typing,
/// so filling in a form becomes one save.
pub fn typing() -> ReadSignal<bool> {
    let (typing, set) = signal(false);
    let input = window_event_listener(leptos::ev::input, move |ev| {
        if is_text_field(ev.target()) {
            set.set(true);
        }
    });
    let focus = window_event_listener(leptos::ev::focusout, move |ev| {
        if !is_text_field(ev.related_target()) {
            set.set(false);
        }
    });
    // A dialog that closes takes its field along, without a «focusout» in every browser.
    let click = window_event_listener(leptos::ev::click, move |ev| {
        if !is_text_field(ev.target()) {
            set.set(false);
        }
    });
    let keys = window_event_listener(leptos::ev::keydown, move |ev| {
        let key = ev.key();
        if key == "Escape" || (key == "Enter" && tag_of(ev.target()).as_deref() != Some("textarea")) {
            set.set(false);
        }
    });
    on_cleanup(move || {
        input.remove();
        focus.remove();
        click.remove();
        keys.remove();
    });
    typing
}

fn tag_of(target: Option<EventTarget>) -> Option<String> {
    Some(target?.dyn_into::<Element>().ok()?.tag_name().to_lowercase())
}

/// Where letters are typed; not a list to choose from, a checkbox or a slider.
pub fn is_text_field(target: Option<EventTarget>) -> bool {
    let Some(element) = target.and_then(|t| t.dyn_into::<Element>().ok()) else { return false };
    match element.tag_name().to_lowercase().as_str() {
        "textarea" => true,
        "input" => {
            let kind = element.get_attribute("type").unwrap_or_default().to_lowercase();
            !matches!(kind.as_str(), "checkbox" | "radio" | "button" | "submit" | "range" | "file")
        }
        _ => element.get_attribute("contenteditable").is_some_and(|v| v != "false"),
    }
}

/// One of the main tabs in the header, not a choice within a page.
pub fn is_main_tab(target: Option<EventTarget>) -> bool {
    target
        .and_then(|t| t.dyn_into::<Element>().ok())
        .is_some_and(|e| e.closest(".header > .tabs [role='tab']").ok().flatten().is_some())
}
