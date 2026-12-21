//! The marker of a tab row that slides to the chosen tab, as on iOS. The apps style it:
//! `.tabs--marked::before` stands at `--marker-x/-y/-w/-h`, and `.tab-panel` fades in.

use leptos::prelude::*;
use wasm_bindgen::JsCast;
use web_sys::{Element, HtmlElement};

/// Puts the marker of `row` under its active tab (`.tab--active`).
fn place(row: &Element) {
    let Ok(Some(active)) = row.query_selector(".tab--active") else { return };
    let active: HtmlElement = active.unchecked_into();
    let row: &HtmlElement = row.unchecked_ref();
    let style = row.style();
    for (name, value) in [
        ("--marker-x", active.offset_left()),
        ("--marker-y", active.offset_top()),
        ("--marker-w", active.offset_width()),
        ("--marker-h", active.offset_height()),
    ] {
        let _ = style.set_property(name, &format!("{value}px"));
    }
    // From now on the marker stands for the active tab; placed first, it does not slide in.
    let _ = row.class_list().add_1("tabs--marked");
}

/// Keeps the marker of the tab row `row` under its active tab: whenever `track` changes and
/// when the window changes its size.
pub fn slide_marker(row: impl Fn() -> Option<Element> + Copy + 'static, track: impl Fn() + 'static) {
    Effect::new(move |_| {
        track();
        if let Some(row) = row() {
            place(&row);
        }
    });
    let resize = window_event_listener(leptos::ev::resize, move |_| {
        if let Some(row) = row() {
            place(&row);
        }
    });
    on_cleanup(move || resize.remove());
}
