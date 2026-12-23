//! The marker of a tab row that slides to the chosen tab, as on iOS: a
//! `.tab-marker` element at the start of the row, which the apps style.
//! `.tabs--marked` tells them it stands; `.tab-panel` fades in.
//!
//! The marker moves with the Web Animations API, from where it stood to the new
//! tab. A CSS transition driven by custom properties showed the marker at the
//! new tab for a frame first on Safari (iPhone), then slid it from the old one.
//!
//! Leptos keeps the `.tab-panel` element when the tab changes and only swaps
//! what is in it, so its fade would run once, on the first tab: the new content
//! stood there at once, and only the marker moved. [`replay_fade`] starts the
//! fade again with each change.

use leptos::prelude::*;
use wasm_bindgen::{JsCast, JsValue};
use web_sys::{Element, HtmlElement};

/// How long the marker slides and how, as in the apps' style sheets before.
const SLIDE_MS: f64 = 300.0;
const SLIDE_EASING: &str = "cubic-bezier(0.3, 0.7, 0.2, 1)";

/// The marker of `row`, made the first time.
fn marker_of(row: &HtmlElement) -> Option<HtmlElement> {
    if let Ok(Some(marker)) = row.query_selector(":scope > .tab-marker") {
        return marker.dyn_into().ok();
    }
    let marker: HtmlElement = window().document()?.create_element("span").ok()?.dyn_into().ok()?;
    marker.set_class_name("tab-marker");
    let _ = marker.set_attribute("aria-hidden", "true");
    let _ = row.prepend_with_node_1(&marker);
    Some(marker)
}

/// Whether the person asked for less motion.
fn reduced_motion() -> bool {
    window()
        .match_media("(prefers-reduced-motion: reduce)")
        .ok()
        .flatten()
        .is_some_and(|query| query.matches())
}

/// One keyframe of the marker.
fn frame(transform: &str, width: &str, height: &str) -> JsValue {
    let frame = js_sys::Object::new();
    for (name, value) in [("transform", transform), ("width", width), ("height", height)] {
        let _ = js_sys::Reflect::set(&frame, &name.into(), &value.into());
    }
    frame.into()
}

/// Puts the marker of `row` under its active tab (`.tab--active`); with `slide`, it
/// slides there from where it stood.
fn place(row: &Element, slide: bool) {
    let Ok(Some(active)) = row.query_selector(".tab--active") else { return };
    let active: HtmlElement = active.unchecked_into();
    // The row is hidden while typing on a phone: nothing to measure. Until the marker
    // was placed once, the active tab has a background of its own.
    if active.offset_width() == 0 {
        return;
    }
    let row: &HtmlElement = row.unchecked_ref();
    let Some(marker) = marker_of(row) else { return };
    let style = marker.style();
    let placed_before = !style.get_property_value("transform").unwrap_or_default().is_empty();
    // Where the marker is seen now, also halfway through a slide.
    let seen = window().get_computed_style(&marker).ok().flatten();
    let value = |name: &str| seen.as_ref().and_then(|seen| seen.get_property_value(name).ok()).unwrap_or_default();
    let (from_transform, from_width, from_height) = (value("transform"), value("width"), value("height"));
    let to_transform = format!("translate({}px, {}px)", active.offset_left(), active.offset_top());
    let to_width = format!("{}px", active.offset_width());
    let to_height = format!("{}px", active.offset_height());
    let _ = style.set_property("transform", &to_transform);
    let _ = style.set_property("width", &to_width);
    let _ = style.set_property("height", &to_height);
    // From now on the marker stands for the active tab; placed first, it does not slide in.
    let _ = row.class_list().add_1("tabs--marked");
    if !slide || !placed_before || reduced_motion() {
        return;
    }
    let frames = js_sys::Array::of2(
        &frame(&from_transform, &from_width, &from_height),
        &frame(&to_transform, &to_width, &to_height),
    );
    let options = js_sys::Object::new();
    let _ = js_sys::Reflect::set(&options, &"duration".into(), &SLIDE_MS.into());
    let _ = js_sys::Reflect::set(&options, &"easing".into(), &SLIDE_EASING.into());
    // `Element.animate`; where it is missing, the marker simply stands at the new tab.
    if let Ok(animate) = js_sys::Reflect::get(&marker, &"animate".into())
        && let Some(animate) = animate.dyn_ref::<js_sys::Function>()
    {
        let _ = animate.call2(&marker, &frames, &options);
    }
}

/// The panels the tab row `row` switches: the nearest `.tab-panel`s around it
/// that do not hold the row itself (a row inside a panel switches no panel).
fn panels_of(row: &Element) -> Vec<HtmlElement> {
    let mut at = row.parent_element();
    while let Some(container) = at {
        let found: Vec<HtmlElement> = container
            .query_selector_all(".tab-panel")
            .map(|list| (0..list.length()).filter_map(|i| list.item(i)).collect::<Vec<_>>())
            .unwrap_or_default()
            .into_iter()
            .filter_map(|node| node.dyn_into::<HtmlElement>().ok())
            .filter(|panel| !panel.contains(Some(row)))
            .collect();
        if !found.is_empty() {
            return found;
        }
        at = container.parent_element();
    }
    Vec::new()
}

/// Starts the fade of the panels of `row` again (see the module's documentation).
fn replay_fade(row: &Element) {
    for panel in panels_of(row) {
        let style = panel.style();
        let _ = style.set_property("animation", "none");
        // Reading the layout makes the browser take the pause, so the fade starts over.
        let _ = panel.offset_width();
        let _ = style.remove_property("animation");
    }
}

/// Keeps the marker of the tab row `row` under its active tab: whenever `track` changes and
/// when the window changes its size. With each change the new tab fades in.
pub fn slide_marker(row: impl Fn() -> Option<Element> + Copy + 'static, track: impl Fn() + 'static) {
    Effect::new(move |placed: Option<bool>| {
        track();
        let Some(row) = row() else { return false };
        place(&row, placed == Some(true));
        if placed == Some(true) {
            replay_fade(&row);
        }
        true
    });
    let resize = window_event_listener(leptos::ev::resize, move |_| {
        if let Some(row) = row() {
            place(&row, false);
        }
    });
    on_cleanup(move || resize.remove());
}
