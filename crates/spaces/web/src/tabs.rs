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
//! It moves like a drop: the edge in front runs ahead, the one behind follows,
//! and both spring a little. It is lifted meanwhile
//! (`.tabs--lifted`), and a finger can drag it to another tab ([`make_draggable`]).
//!
//! Leptos keeps the `.tab-panel` element when the tab changes and only swaps
//! what is in it, so its fade would run once, on the first tab: the new content
//! stood there at once, and only the marker moved. [`replay_fade`] starts the
//! fade again with each change.

use std::cell::Cell;
use std::rc::Rc;

use leptos::prelude::*;
use wasm_bindgen::closure::Closure;
use wasm_bindgen::{JsCast, JsValue};
use web_sys::{Element, Event, HtmlElement, PointerEvent};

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

/// How long the marker slides, and in how many steps its way is described.
const SLIDE_MS: f64 = 480.0;
const SLIDE_STEPS: u32 = 24;

/// How far a spring has come at `t` (0 to 1): from 0 to 1, a little beyond and back.
/// `damping` is how fast it calms down, `speed` how fast it swings.
fn spring(t: f64, damping: f64, speed: f64) -> f64 {
    if t >= 1.0 {
        return 1.0;
    }
    1.0 - (-damping * t).exp() * ((speed * t).cos() + damping / speed * (speed * t).sin())
}

/// Left edge and width of the marker at `t` (0 to 1) of its slide between two places
/// (left edge, width), never beyond the row, which is `limit` wide.
fn drop_at(t: f64, from: (f64, f64), to: (f64, f64), limit: f64) -> (f64, f64) {
    let (ahead, behind) = (spring(t, 7.0, 6.0), spring(t, 6.0, 4.0));
    let (left_part, right_part) = if to.0 >= from.0 { (behind, ahead) } else { (ahead, behind) };
    let between = |a: f64, b: f64, part: f64| (a + (b - a) * part).clamp(0.0, limit.max(0.0));
    let left = between(from.0, to.0, left_part);
    let right = between(from.0 + from.1, to.0 + to.1, right_part);
    (left, (right - left).max(0.0))
}

/// Where a computed `transform` moves an element to: `matrix(a, b, c, d, x, y)`.
fn moved_by(transform: &str) -> Option<(f64, f64)> {
    let numbers = transform.strip_prefix("matrix(")?.strip_suffix(')')?;
    let numbers: Vec<f64> = numbers.split(',').filter_map(|number| number.trim().parse().ok()).collect();
    (numbers.len() == 6).then(|| (numbers[4], numbers[5]))
}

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
    // Let go of by the finger: read above where it was, from here on it slides by itself.
    let _ = row.class_list().remove_1("tabs--dragged");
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
        let _ = row.class_list().remove_1("tabs--lifted");
        return;
    };
    // It waits where it is seen now; the new place becomes its own only after the slide.
    set_place(&marker, &from_transform, &from_width, &from_height);
    stop_slides(&marker);
    let pixels = |value: &str| value.trim_end_matches("px").parse::<f64>().unwrap_or_default();
    let to = (f64::from(active.offset_left()), f64::from(active.offset_width()));
    let (from_x, from_y) = moved_by(&from_transform).unwrap_or((to.0, f64::from(active.offset_top())));
    let from = (from_x, pixels(&from_width));
    let limit = f64::from(row.client_width());
    let frames = js_sys::Array::new();
    frames.push(&frame(&from_transform, &from_width, &from_height));
    for step in 1..SLIDE_STEPS {
        let t = f64::from(step) / f64::from(SLIDE_STEPS);
        let (left, width) = drop_at(t, from, to, limit);
        let calm = 1.0 - (1.0 - t).powi(3);
        let top = from_y + (f64::from(active.offset_top()) - from_y) * calm;
        let height = pixels(&from_height) + (f64::from(active.offset_height()) - pixels(&from_height)) * calm;
        frames.push(&frame(&format!("translate({left}px, {top}px)"), &format!("{width}px"), &format!("{height}px")));
    }
    frames.push(&frame(&to_transform, &to_width, &to_height));
    let _ = row.class_list().add_1("tabs--lifted");
    let options = js_sys::Object::new();
    let _ = js_sys::Reflect::set(&options, &"duration".into(), &SLIDE_MS.into());
    // Holds the marker at the new tab until its own style says so, too.
    let _ = js_sys::Reflect::set(&options, &"fill".into(), &"both".into());
    let Ok(animation) = animate.call2(&marker, &frames, &options) else {
        set_place(&marker, &to_transform, &to_width, &to_height);
        let _ = row.class_list().remove_1("tabs--lifted");
        return;
    };
    // Not called for a slide that was cancelled: the next one has taken over.
    let finished = Closure::once_into_js({
        let animation = animation.clone();
        let row = row.clone();
        move || {
            set_place(&marker, &to_transform, &to_width, &to_height);
            call(&animation, "cancel");
            // A finger may already be dragging it again.
            if !row.class_list().contains("tabs--dragged") {
                let _ = row.class_list().remove_1("tabs--lifted");
            }
        }
    });
    let _ = js_sys::Reflect::set(&animation, &"onfinish".into(), &finished);
}

/// How far a finger moves sideways before it drags the marker instead of tapping.
const DRAG_START_PX: f64 = 8.0;
/// How long after a drag the browser's own click is ignored.
const CLICK_AFTER_DRAG_MS: f64 = 400.0;
/// How long after a drag Safari on the iPhone may leave out the click of a new tap.
const TAP_AFTER_DRAG_MS: f64 = 1000.0;

/// A finger on a row of tabs.
#[derive(Clone, Copy)]
struct Press {
    pointer: i32,
    start_x: f64,
    dragging: bool,
    /// Soon after a drag: the tap is turned into a click here.
    after_drag: bool,
}

/// The tabs of `row`, from left to right.
fn tabs_of(row: &Element) -> Vec<HtmlElement> {
    row.query_selector_all(":scope > .tab")
        .map(|list| (0..list.length()).filter_map(|i| list.item(i)).filter_map(|node| node.dyn_into().ok()).collect())
        .unwrap_or_default()
}

/// Puts the marker below a finger at `client_x` and says which tab is there.
fn drag_to(row: &HtmlElement, client_x: f64) -> Option<HtmlElement> {
    let tabs = tabs_of(row);
    let marker = marker_of(row)?;
    let x = client_x - row.get_bounding_client_rect().left() - f64::from(row.client_left());
    let middle = |tab: &HtmlElement| f64::from(tab.offset_left()) + f64::from(tab.offset_width()) / 2.0;
    let under = tabs.iter().min_by(|a, b| (middle(a) - x).abs().total_cmp(&(middle(b) - x).abs()))?.clone();
    let (first, last) = (tabs.first()?, tabs.last()?);
    let width = f64::from(under.offset_width());
    let leftmost = f64::from(first.offset_left());
    let rightmost = (f64::from(last.offset_left() + last.offset_width()) - width).max(leftmost);
    let left = (x - width / 2.0).clamp(leftmost, rightmost);
    set_place(
        &marker,
        &format!("translate({left}px, {}px)", under.offset_top()),
        &format!("{width}px"),
        &format!("{}px", under.offset_height()),
    );
    stop_slides(&marker);
    for tab in &tabs {
        let _ = tab.class_list().toggle_with_force("tab--under", *tab == under);
    }
    Some(under)
}

/// Lets a finger drag the marker of the tab row `row`, as on the iPhone: the tab
/// it is let go over is chosen, with a click like any other. Does nothing the second time.
fn make_draggable(row: &Element) {
    if row.has_attribute("data-draggable") {
        return;
    }
    let _ = row.set_attribute("data-draggable", "");
    let press: Rc<Cell<Option<Press>>> = Rc::default();
    let dragged_at = Rc::new(Cell::new(f64::NEG_INFINITY));
    let listen = |name: &str, capture: bool, listener: Box<dyn Fn(Event)>| {
        let listener = Closure::<dyn Fn(Event)>::wrap(listener).into_js_value();
        let _ = row.add_event_listener_with_callback_and_bool(name, listener.unchecked_ref(), capture);
    };
    let row_of = |event: &Event| event.current_target().and_then(|row| row.dyn_into::<HtmlElement>().ok());

    listen("pointerdown", false, {
        let (press, dragged_at) = (press.clone(), dragged_at.clone());
        Box::new(move |event| {
            let event: PointerEvent = event.unchecked_into();
            // A new tap counts, however soon after a drag.
            let after_drag = js_sys::Date::now() - dragged_at.replace(f64::NEG_INFINITY) < TAP_AFTER_DRAG_MS;
            if event.is_primary() && event.button() == 0 {
                let (pointer, start_x) = (event.pointer_id(), f64::from(event.client_x()));
                press.set(Some(Press { pointer, start_x, dragging: false, after_drag }));
            }
        })
    });
    listen("pointermove", false, {
        let press = press.clone();
        Box::new(move |event| {
            let Some(row) = row_of(&event) else { return };
            let event: PointerEvent = event.unchecked_into();
            let Some(mut now) = press.get().filter(|press| press.pointer == event.pointer_id()) else { return };
            // The mouse was let go outside the bar before it became a drag.
            if event.buttons() == 0 {
                press.set(None);
                return;
            }
            let x = f64::from(event.client_x());
            if !now.dragging {
                if (x - now.start_x).abs() < DRAG_START_PX {
                    return;
                }
                now.dragging = true;
                press.set(Some(now));
                let _ = row.set_pointer_capture(now.pointer);
                let _ = row.class_list().add_2("tabs--dragged", "tabs--lifted");
            }
            drag_to(&row, x);
        })
    });
    for name in ["pointerup", "pointercancel"] {
        let (press, dragged_at) = (press.clone(), dragged_at.clone());
        listen(
            name,
            false,
            Box::new(move |event| {
                let Some(row) = row_of(&event) else { return };
                let chosen = event.type_() == "pointerup";
                let event: PointerEvent = event.unchecked_into();
                let Some(last) = press.get().filter(|press| press.pointer == event.pointer_id()) else { return };
                press.set(None);
                if !last.dragging {
                    let tapped = event.target().and_then(|target| target.dyn_into::<Element>().ok());
                    let tab = tapped.and_then(|target| target.closest(".tab").ok().flatten());
                    if let Some(tab) = tab.filter(|_| chosen && last.after_drag) {
                        // The browser's own click, if it comes after all, is then ignored.
                        dragged_at.set(js_sys::Date::now());
                        tab.unchecked_into::<HtmlElement>().click();
                    }
                    return;
                }
                dragged_at.set(js_sys::Date::now());
                let under = if chosen { drag_to(&row, f64::from(event.client_x())) } else { None };
                for tab in tabs_of(&row) {
                    let _ = tab.class_list().remove_1("tab--under");
                }
                match under.filter(|tab| !tab.class_list().contains("tab--active")) {
                    // The change of the tab moves the marker (`slide_marker`).
                    Some(tab) => tab.click(),
                    None => place(&row, true),
                }
            }),
        );
    }
    // Some browsers click the tab the drag began on; that would undo the choice.
    listen(
        "click",
        true,
        Box::new(move |event| {
            if event.is_trusted() && js_sys::Date::now() - dragged_at.get() < CLICK_AFTER_DRAG_MS {
                event.stop_propagation();
                event.prevent_default();
            }
        }),
    );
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
        make_draggable(&row);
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

#[cfg(test)]
mod tests {
    use super::{drop_at, moved_by};

    #[test]
    fn the_drop_starts_and_ends_in_place() {
        let (from, to) = ((4.0, 80.0), (170.0, 90.0));
        assert_eq!(drop_at(0.0, from, to, 264.0), from);
        assert_eq!(drop_at(1.0, from, to, 264.0), to);
    }

    #[test]
    fn the_drop_stretches_both_ways_and_stays_in_the_row() {
        for (from, to) in [((4.0, 80.0), (180.0, 80.0)), ((180.0, 80.0), (4.0, 80.0))] {
            assert!(drop_at(0.2, from, to, 264.0).1 > 100.0);
            for step in 0..=100 {
                let (left, width) = drop_at(f64::from(step) / 100.0, from, to, 264.0);
                assert!(left >= 0.0 && left + width <= 264.0 + 1e-9);
            }
        }
    }

    #[test]
    fn reads_where_the_marker_is_seen() {
        assert_eq!(moved_by("matrix(1, 0, 0, 1, 12.5, 4)"), Some((12.5, 4.0)));
        assert_eq!(moved_by("none"), None);
    }
}
