//! The marker of a tab row that slides to the chosen tab, as on iOS: a
//! `.tab-marker` element at the start of the row, which the apps style.
//! `.tabs--marked` tells them it stands; `.tab-panel` fades in.
//!
//! The marker moves with the Web Animations API, from where it stood to the new
//! tab. A CSS transition driven by custom properties showed the marker at the
//! new tab for a frame first on Safari (iPhone), then slid it from the old one.
//! The same happened when a tab changed while something scrolled (swiping the
//! charts in Finanzen), where Safari may start the animation a frame late. So the
//! marker's own style stays at the old tab until the slide is over: a late start
//! shows the old place, never the new one.
//!
//! Leptos keeps the `.tab-panel` element when the tab changes and only swaps
//! what is in it, so its fade would run once, on the first tab: the new content
//! stood there at once, and only the marker moved. [`replay_fade`] starts the
//! fade again with each change.

use leptos::prelude::*;
use wasm_bindgen::closure::Closure;
use wasm_bindgen::{JsCast, JsValue};
use web_sys::{Element, HtmlElement};

/// The drawing of a main tab, by its name: the same name means the same in every app.
fn tab_icon(label: &str) -> &'static str {
    match label {
        "Übersicht" => {
            r#"<rect x="4" y="4" width="6.5" height="6.5" rx="1.8"/><rect x="13.5" y="4" width="6.5" height="6.5" rx="1.8"/><rect x="4" y="13.5" width="6.5" height="6.5" rx="1.8"/><rect x="13.5" y="13.5" width="6.5" height="6.5" rx="1.8"/>"#
        }
        "Projektion" => r#"<path d="M3 17l6-6 4 4 8-8"/><path d="M15 7h6v6"/>"#,
        "Plan" => {
            r#"<rect x="5" y="4.5" width="14" height="16.5" rx="2.5"/><path d="M9 4.5a1.5 1.5 0 0 1 1.5-1.5h3a1.5 1.5 0 0 1 1.5 1.5V6H9z"/><path d="M9 11h6M9 15.5h4"/>"#
        }
        "Rendite" => {
            r#"<path d="M18 6L6 18"/><circle cx="7.5" cy="7.5" r="2.7"/><circle cx="16.5" cy="16.5" r="2.7"/>"#
        }
        "Versionen" => {
            r#"<path d="M4 5v4.5h4.5"/><path d="M4.4 9.5A8.2 8.2 0 1 1 3.8 13"/><path d="M12 8v4.5l3 1.8"/>"#
        }
        "Gerichte" => r#"<path d="M5 3v5a3 3 0 0 0 6 0V3M8 3v18"/><path d="M18 21V3c-2.6 1.6-3.7 5.2-3.7 10H18"/>"#,
        "Rezepte" => {
            r#"<path d="M12 6.2C10 4.7 7 4.2 3.5 4.2v14c3.5 0 6.5 .5 8.5 2 2-1.5 5-2 8.5-2v-14c-3.5 0-6.5 .5-8.5 2z"/><path d="M12 6.2v14"/>"#
        }
        "Vorgaben" => {
            r#"<path d="M4 7.5h8.5M17.5 7.5H20M4 16.5h2.5M11.5 16.5H20"/><circle cx="15" cy="7.5" r="2.5"/><circle cx="9" cy="16.5" r="2.5"/>"#
        }
        "Liste" => r#"<path d="M4 6l1.5 1.5L8 5M4 12l1.5 1.5L8 11M4 18l1.5 1.5L8 17M12 6.5h8M12 12.5h8M12 18.5h8"/>"#,
        "Läden" => {
            r#"<path d="M5 11.5V20h14v-8.5"/><path d="M3.5 9.5L5.5 4h13l2 5.5a2.8 2.8 0 0 1-5.67 0 2.83 2.83 0 0 1-5.66 0 2.8 2.8 0 0 1-5.67 0z"/><path d="M10 20v-4.5h4V20"/>"#
        }
        _ => "",
    }
}

/// What a main tab shows, as on the iPhone: its drawing and its name below.
pub fn tab_face(label: &'static str) -> impl IntoView {
    view! {
        <svg class="tab__icon" viewBox="0 0 24 24" aria-hidden="true" inner_html=tab_icon(label)></svg>
        <span class="tab__label">{label}</span>
    }
}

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
    window().match_media("(prefers-reduced-motion: reduce)").ok().flatten().is_some_and(|query| query.matches())
}

/// One keyframe of the marker.
fn frame(transform: &str, width: &str, height: &str) -> JsValue {
    let frame = js_sys::Object::new();
    for (name, value) in [("transform", transform), ("width", width), ("height", height)] {
        let _ = js_sys::Reflect::set(&frame, &name.into(), &value.into());
    }
    frame.into()
}

/// Puts the marker itself somewhere, without a slide.
fn set_place(marker: &HtmlElement, transform: &str, width: &str, height: &str) {
    let style = marker.style();
    let _ = style.set_property("transform", transform);
    let _ = style.set_property("width", width);
    let _ = style.set_property("height", height);
}

/// Calls a method without arguments, if the object has it.
fn call(object: &JsValue, method: &str) -> Option<JsValue> {
    js_sys::Reflect::get(object, &method.into()).ok()?.dyn_ref::<js_sys::Function>()?.call0(object).ok()
}

/// Ends the slides of `marker` that still run or hold it at their end.
fn stop_slides(marker: &HtmlElement) {
    if let Some(slides) = call(marker, "getAnimations") {
        for slide in js_sys::Array::from(&slides).iter() {
            call(&slide, "cancel");
        }
    }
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
    let placed_before = !marker.style().get_property_value("transform").unwrap_or_default().is_empty();
    // Where the marker is seen now, also halfway through a slide.
    let seen = window().get_computed_style(&marker).ok().flatten();
    let value = |name: &str| seen.as_ref().and_then(|seen| seen.get_property_value(name).ok()).unwrap_or_default();
    let (from_transform, from_width, from_height) = (value("transform"), value("width"), value("height"));
    let to_transform = format!("translate({}px, {}px)", active.offset_left(), active.offset_top());
    let to_width = format!("{}px", active.offset_width());
    let to_height = format!("{}px", active.offset_height());
    // From now on the marker stands for the active tab; placed first, it does not slide in.
    let _ = row.class_list().add_1("tabs--marked");
    // `Element.animate`; where it is missing, the marker simply stands at the new tab.
    let animate = js_sys::Reflect::get(&marker, &"animate".into())
        .ok()
        .and_then(|animate| animate.dyn_into::<js_sys::Function>().ok());
    let Some(animate) = animate.filter(|_| slide && placed_before && !reduced_motion()) else {
        set_place(&marker, &to_transform, &to_width, &to_height);
        stop_slides(&marker);
        return;
    };
    // It waits where it is seen now; the new place becomes its own only after the slide.
    set_place(&marker, &from_transform, &from_width, &from_height);
    stop_slides(&marker);
    let frames = js_sys::Array::of2(
        &frame(&from_transform, &from_width, &from_height),
        &frame(&to_transform, &to_width, &to_height),
    );
    let options = js_sys::Object::new();
    let _ = js_sys::Reflect::set(&options, &"duration".into(), &SLIDE_MS.into());
    let _ = js_sys::Reflect::set(&options, &"easing".into(), &SLIDE_EASING.into());
    // Holds the marker at the new tab until its own style says so, too.
    let _ = js_sys::Reflect::set(&options, &"fill".into(), &"both".into());
    let Ok(animation) = animate.call2(&marker, &frames, &options) else {
        set_place(&marker, &to_transform, &to_width, &to_height);
        return;
    };
    // Not called for a slide that was cancelled: the next one has taken over.
    let finished = Closure::once_into_js({
        let animation = animation.clone();
        move || {
            set_place(&marker, &to_transform, &to_width, &to_height);
            call(&animation, "cancel");
        }
    });
    let _ = js_sys::Reflect::set(&animation, &"onfinish".into(), &finished);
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
