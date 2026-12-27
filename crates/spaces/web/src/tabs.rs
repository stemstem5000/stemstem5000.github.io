//! The marker of a tab row that slides to the chosen tab, as on iOS: a
//! `.tab-marker` element at the start of the row, which the apps style.
//! `.tabs--marked` tells them it stands; `.tab-panel` fades in.
//!
//! Every frame is drawn from here: springs pull the marker to its tab, and while it
//! is on its way it is lifted to a drop of glass (lens.rs). CSS transitions and
//! the Web Animations API showed the marker at the new tab for a frame first on
//! Safari (iPhone). Springs also go on smoothly after a pause, such as when the new
//! tab takes long to draw, and from wherever the marker is, also below a finger
//! that drags it to another tab ([`make_draggable`]).
//!
//! Leptos keeps the `.tab-panel` element when the tab changes and only swaps
//! what is in it, so its fade would run once, on the first tab: the new content
//! stood there at once, and only the marker moved. [`replay_fade`] starts the
//! fade again with each change.

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use leptos::prelude::*;
use wasm_bindgen::JsCast;
use wasm_bindgen::closure::Closure;
use web_sys::{Element, Event, HtmlElement, PointerEvent};

use crate::lens::{Area, Lens, area_of};

/// The drawing of a main tab, by its name: the same name means the same in every app.
fn tab_icon(label: &str) -> &'static str {
    match label {
        "Übersicht" | "Overview" => {
            r#"<rect x="4" y="4" width="6.5" height="6.5" rx="1.8"/><rect x="13.5" y="4" width="6.5" height="6.5" rx="1.8"/><rect x="4" y="13.5" width="6.5" height="6.5" rx="1.8"/><rect x="13.5" y="13.5" width="6.5" height="6.5" rx="1.8"/>"#
        }
        "Projektion" | "Projection" => r#"<path d="M3 17l6-6 4 4 8-8"/><path d="M15 7h6v6"/>"#,
        "Plan" => {
            r#"<rect x="5" y="4.5" width="14" height="16.5" rx="2.5"/><path d="M9 4.5a1.5 1.5 0 0 1 1.5-1.5h3a1.5 1.5 0 0 1 1.5 1.5V6H9z"/><path d="M9 11h6M9 15.5h4"/>"#
        }
        "Risiko" | "Risk" => {
            r#"<path d="M12 3.5l7 2.6v5.2c0 4.4-2.9 7.5-7 9.2-4.1-1.7-7-4.8-7-9.2V6.1z"/><path d="M12 8.5v4M12 15.6v.1"/>"#
        }
        "Rendite" | "Return" => {
            r#"<path d="M18 6L6 18"/><circle cx="7.5" cy="7.5" r="2.7"/><circle cx="16.5" cy="16.5" r="2.7"/>"#
        }
        "Versionen" | "Versions" => {
            r#"<path d="M4 5v4.5h4.5"/><path d="M4.4 9.5A8.2 8.2 0 1 1 3.8 13"/><path d="M12 8v4.5l3 1.8"/>"#
        }
        "Gerichte" | "Dishes" => {
            r#"<path d="M5 3v5a3 3 0 0 0 6 0V3M8 3v18"/><path d="M18 21V3c-2.6 1.6-3.7 5.2-3.7 10H18"/>"#
        }
        "Rezepte" | "Recipes" => {
            r#"<path d="M12 6.2C10 4.7 7 4.2 3.5 4.2v14c3.5 0 6.5 .5 8.5 2 2-1.5 5-2 8.5-2v-14c-3.5 0-6.5 .5-8.5 2z"/><path d="M12 6.2v14"/>"#
        }
        "Vorgaben" | "Preferences" => {
            r#"<path d="M4 7.5h8.5M17.5 7.5H20M4 16.5h2.5M11.5 16.5H20"/><circle cx="15" cy="7.5" r="2.5"/><circle cx="9" cy="16.5" r="2.5"/>"#
        }
        "Liste" | "List" => {
            r#"<path d="M4 6l1.5 1.5L8 5M4 12l1.5 1.5L8 11M4 18l1.5 1.5L8 17M12 6.5h8M12 12.5h8M12 18.5h8"/>"#
        }
        "Läden" | "Shops" => {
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

/// How fast the marker goes to its tab, follows a finger, is lifted and laid down.
const GO: f64 = 22.0;
const FOLLOW: f64 = 45.0;
const LIFT: f64 = 38.0;
const LAY_DOWN: f64 = 17.0;
/// It stays lifted at least this long, and until it is this close to its tab.
const LIFTED_S: f64 = 0.2;
const CLOSE_PX: f64 = 6.0;
/// How much larger than its tab the drop is, on each side: in the main tabs, in the others.
const LARGER_MAIN: (f64, f64) = (10.0, 6.0);
const LARGER: (f64, f64) = (7.0, 4.0);
/// The main tabs themselves grow a little, too.
const BAR_GROWS: f64 = 0.02;
/// The drop is soft: long and flat while it gets faster, narrow and high when it brakes,
/// the more so the faster it was. Its middle is followed by a slower speed (behind by
/// `TRAIL_S`); the difference of the two says how much it is stretched (above 0) or
/// squashed (below 0), as a share of its width.
const TRAIL_S: f64 = 0.19;
const STRETCH: f64 = 0.00007;
const SQUASH: f64 = 0.00068;
const SOFTEST: (f64, f64) = (-0.28, 0.16);
/// How fast it takes on that shape, and how much of it goes to the height.
const YIELD: f64 = 18.0;
const TO_HEIGHT: f64 = 0.85;
/// The longest step in time between two frames: after a pause it goes on where it was.
const LONGEST_STEP_S: f64 = 1.0 / 30.0;

/// A value that a spring pulls to its goal.
#[derive(Clone, Copy, Debug, Default)]
struct Spring {
    at: f64,
    speed: f64,
    goal: f64,
}

impl Spring {
    /// `pace` is how fast it gets there; it hardly swings beyond.
    fn step(&mut self, seconds: f64, pace: f64) {
        const DAMPING: f64 = 0.9;
        let steps = (seconds / 0.004).ceil().max(1.0);
        let step = seconds / steps;
        for _ in 0..steps as u32 {
            self.speed += (pace * pace * (self.goal - self.at) - 2.0 * DAMPING * pace * self.speed) * step;
            self.at += self.speed * step;
        }
    }

    fn jump(&mut self, to: f64) {
        *self = Self { at: to, speed: 0.0, goal: to };
    }

    fn rests(&self, within: f64) -> bool {
        (self.goal - self.at).abs() < within && self.speed.abs() < within * 20.0
    }
}

/// The marker of a row on its way.
#[derive(Default)]
struct Glide {
    left: Spring,
    top: Spring,
    width: Spring,
    height: Spring,
    lift: Spring,
    /// How much it is stretched or squashed, and the slower speed that says so.
    shape: Spring,
    trail: f64,
    /// Since when it goes to its tab, in seconds of this glide.
    seconds: f64,
    /// A finger rests on the marker, or drags it.
    held: bool,
    dragged: bool,
    last_frame: Option<f64>,
    running: bool,
    lens: Option<Lens>,
}

impl Glide {
    fn springs(&mut self) -> [&mut Spring; 4] {
        [&mut self.left, &mut self.top, &mut self.width, &mut self.height]
    }

    fn head_for(&mut self, area: Area) {
        let goals = [area.left, area.top, area.width, area.height];
        for (spring, goal) in self.springs().into_iter().zip(goals) {
            spring.goal = goal;
        }
    }

    fn jump_to(&mut self, area: Area) {
        self.head_for(area);
        for spring in self.springs() {
            spring.jump(spring.goal);
        }
        self.lift.jump(0.0);
        self.shape.jump(0.0);
        self.trail = 0.0;
    }

    /// One frame further; whether there is more to come.
    fn step(&mut self, seconds: f64) -> bool {
        self.seconds += seconds;
        let pace = if self.dragged { FOLLOW } else { GO };
        for spring in self.springs() {
            spring.step(seconds, pace);
        }
        let speed = self.speed();
        self.trail += (speed - self.trail) * (1.0 - (-seconds / TRAIL_S).exp());
        let ahead = (speed - self.trail) * self.direction();
        let shape = ahead * if ahead > 0.0 { STRETCH } else { SQUASH };
        self.shape.goal = shape.clamp(SOFTEST.0, SOFTEST.1);
        self.shape.step(seconds, YIELD);
        let under_way = self.seconds < LIFTED_S || (self.left.goal - self.left.at).abs() > CLOSE_PX;
        self.lift.goal = if self.held || under_way { 1.0 } else { 0.0 };
        self.lift.step(seconds, if self.lift.goal > 0.0 { LIFT } else { LAY_DOWN });
        let in_shape = self.shape.goal.abs() < 0.005 && self.shape.rests(0.005);
        let rests =
            self.lift.goal == 0.0 && self.lift.rests(0.02) && in_shape && self.springs().iter().all(|s| s.rests(0.3));
        !rests
    }

    /// How fast the middle of the marker goes, to the right above 0.
    fn speed(&self) -> f64 {
        self.left.speed + self.width.speed / 2.0
    }

    /// Where it came from: 1 on the way to the right, -1 to the left, also just after it arrived.
    fn direction(&self) -> f64 {
        if self.trail < 0.0 { -1.0 } else { 1.0 }
    }

    /// Where the marker is drawn: larger the more it is lifted, in the shape of a soft drop.
    /// Squashed, its front stays where it is and the back runs up to it.
    fn area(&self, larger: (f64, f64)) -> Area {
        let lift = self.lift.at.max(0.0);
        let shape = self.shape.at;
        let (full_width, full_height) = (self.width.at + 2.0 * larger.0 * lift, self.height.at + 2.0 * larger.1 * lift);
        let width = full_width * (1.0 + shape);
        let height = full_height * (1.0 - TO_HEIGHT * shape);
        let to_front = (full_width - width).max(0.0) / 2.0 * self.direction();
        Area {
            left: self.left.at + (self.width.at - width) / 2.0 + to_front,
            top: self.top.at + (self.height.at - height) / 2.0,
            width,
            height,
        }
    }
}

type SharedGlide = Rc<RefCell<Glide>>;

/// Whether `row` holds the main tabs, at the bottom of the screen.
fn is_main(row: &Element) -> bool {
    row.parent_element().is_some_and(|parent| parent.class_list().contains("header"))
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

/// Draws the marker of `row` where `glide` is.
fn draw(row: &HtmlElement, glide: &Glide) {
    let Some(marker) = marker_of(row) else { return };
    let main = is_main(row);
    let area = glide.area(if main { LARGER_MAIN } else { LARGER });
    let lift = glide.lift.at.clamp(0.0, 1.0);
    let style = marker.style();
    let _ = style.set_property("transform", &format!("translate({:.2}px, {:.2}px)", area.left, area.top));
    let _ = style.set_property("width", &format!("{:.2}px", area.width));
    let _ = style.set_property("height", &format!("{:.2}px", area.height));
    let _ = style.set_property("--lift", &format!("{lift:.3}"));
    if let Some(lens) = &glide.lens {
        // Once it stands over its tab, the tab is clear to read.
        let moving = (glide.left.speed.abs() / 250.0).min(1.0);
        // Squashed, the names bend at its rim even when it is laid down already.
        let squashed = (-glide.shape.at * 1.6).max(0.0);
        lens.draw(area, lift, (lift * (0.12 + 0.88 * moving)).max(squashed));
    }
    // Arrived, but still squashed: what of the name is beside the marker has its colour already.
    let arrived = glide.running && glide.lift.goal == 0.0;
    let _ = row.class_list().toggle_with_force("tabs--arrived", arrived);
    if main {
        let grown = format!("scale({:.4})", 1.0 + BAR_GROWS * lift);
        let _ = row.style().set_property("transform", if glide.running { &grown } else { "none" });
    }
}

/// Draws frame after frame until the marker rests.
fn run(row: &HtmlElement, glide: &SharedGlide) {
    {
        let mut now = glide.borrow_mut();
        now.seconds = 0.0;
        if now.running {
            return;
        }
        now.running = true;
        now.last_frame = None;
        if let Some(marker) = marker_of(row) {
            let larger = if is_main(row) { LARGER_MAIN } else { LARGER };
            let size = (now.width.goal + 2.0 * larger.0, now.height.goal + 2.0 * larger.1);
            now.lens = Lens::new(&marker, &tabs_of(row), size);
        }
        let _ = row.class_list().add_1("tabs--lifted");
        draw(row, &now);
    }
    next_frame(row.clone(), glide.clone());
}

fn next_frame(row: HtmlElement, glide: SharedGlide) {
    let frame = Closure::once_into_js(move |time: f64| {
        let goes_on = {
            let mut now = glide.borrow_mut();
            // Laid to rest meanwhile (`rest_at`).
            if !now.running {
                return;
            }
            let passed = now.last_frame.map_or(1.0 / 60.0, |last| (time - last) / 1000.0);
            now.last_frame = Some(time);
            now.step(passed.clamp(0.0, LONGEST_STEP_S)) && row.is_connected()
        };
        if goes_on {
            draw(&row, &glide.borrow());
            next_frame(row, glide);
        } else {
            let mut now = glide.borrow_mut();
            let goal = Area { left: now.left.goal, top: now.top.goal, width: now.width.goal, height: now.height.goal };
            rest_at(&row, &mut now, goal);
        }
    });
    let _ = window().request_animation_frame(frame.unchecked_ref());
}

/// Lays the marker of `row` down at `area`, without a slide.
fn rest_at(row: &HtmlElement, glide: &mut Glide, area: Area) {
    glide.jump_to(area);
    glide.running = false;
    glide.lens = None;
    draw(row, glide);
    let _ = row.class_list().remove_1("tabs--lifted");
}

/// Puts the marker of `row` under its active tab (`.tab--active`); with `slide`, it
/// slides there from where it stood.
fn place(row: &Element, glide: &SharedGlide, slide: bool) {
    let Ok(Some(active)) = row.query_selector(":scope > .tab--active") else { return };
    let active: HtmlElement = active.unchecked_into();
    // The row is hidden while typing on a phone: nothing to measure. Until the marker
    // was placed once, the active tab has a background of its own.
    if active.offset_width() == 0 {
        return;
    }
    let row: &HtmlElement = row.unchecked_ref();
    let Some(marker) = marker_of(row) else { return };
    let placed_before = !marker.style().get_property_value("transform").unwrap_or_default().is_empty();
    // From now on the marker stands for the active tab; placed first, it does not slide in.
    let _ = row.class_list().add_1("tabs--marked");
    let area = area_of(&active);
    if slide && placed_before && !reduced_motion() {
        glide.borrow_mut().head_for(area);
        run(row, glide);
    } else {
        rest_at(row, &mut glide.borrow_mut(), area);
    }
}

/// How far a finger moves sideways before it drags the marker instead of tapping.
const DRAG_START_PX: f64 = 8.0;
/// How long after a drag the browser's own click is ignored.
const CLICK_AFTER_DRAG_MS: f64 = 400.0;
/// How long after a drag Safari on the iPhone may leave out the click of a new tap.
const TAP_AFTER_DRAG_MS: f64 = 1000.0;
/// A finger put down again this soon after a tap: Safari on the iPhone takes that for
/// a double tap and, if the finger stays, shows its magnifier for text. So the tabs
/// keep such a touch from Safari, which then sends no click for it either.
const TOUCH_AGAIN_MS: f64 = 600.0;

/// A finger on a row of tabs.
#[derive(Clone, Copy)]
struct Press {
    pointer: i32,
    start_x: f64,
    dragging: bool,
    /// Soon after a drag or another tap: the tap is turned into a click here.
    click_self: bool,
}

/// The tabs of `row`, from left to right.
fn tabs_of(row: &Element) -> Vec<HtmlElement> {
    row.query_selector_all(":scope > .tab")
        .map(|list| (0..list.length()).filter_map(|i| list.item(i)).filter_map(|node| node.dyn_into().ok()).collect())
        .unwrap_or_default()
}

/// Sends the marker below a finger at `client_x` and says which tab is there.
fn drag_to(row: &HtmlElement, glide: &SharedGlide, client_x: f64) -> Option<HtmlElement> {
    let tabs = tabs_of(row);
    let x = client_x - row.get_bounding_client_rect().left() - f64::from(row.client_left());
    let middle = |tab: &HtmlElement| f64::from(tab.offset_left()) + f64::from(tab.offset_width()) / 2.0;
    let under = tabs.iter().min_by(|a, b| (middle(a) - x).abs().total_cmp(&(middle(b) - x).abs()))?.clone();
    let mut area = area_of(&under);
    let leftmost = area_of(tabs.first()?).left;
    let last = area_of(tabs.last()?);
    let rightmost = (last.left + last.width - area.width).max(leftmost);
    area.left = (x - area.width / 2.0).clamp(leftmost, rightmost);
    if reduced_motion() {
        rest_at(row, &mut glide.borrow_mut(), area);
    } else {
        glide.borrow_mut().head_for(area);
        run(row, glide);
    }
    Some(under)
}

/// Lets a finger drag the marker of the tab row `row`, as on the iPhone: the tab
/// it is let go over is chosen, with a click like any other. Does nothing the second time.
fn make_draggable(row: &Element, glide: &SharedGlide) {
    if row.has_attribute("data-draggable") {
        return;
    }
    let _ = row.set_attribute("data-draggable", "");
    let press: Rc<Cell<Option<Press>>> = Rc::default();
    let dragged_at = Rc::new(Cell::new(f64::NEG_INFINITY));
    let touched_at = Rc::new(Cell::new(f64::NEG_INFINITY));
    let listen = |name: &str, capture: bool, listener: Box<dyn Fn(Event)>| {
        let listener = Closure::<dyn Fn(Event)>::wrap(listener).into_js_value();
        let _ = row.add_event_listener_with_callback_and_bool(name, listener.unchecked_ref(), capture);
    };
    let row_of = |event: &Event| event.current_target().and_then(|row| row.dyn_into::<HtmlElement>().ok());

    listen("pointerdown", false, {
        let (press, dragged_at, touched_at, glide) =
            (press.clone(), dragged_at.clone(), touched_at.clone(), glide.clone());
        Box::new(move |event| {
            let row = row_of(&event);
            let target = event.target().and_then(|target| target.dyn_into::<Element>().ok());
            let event: PointerEvent = event.unchecked_into();
            // A new tap counts, however soon after a drag.
            let after_drag = js_sys::Date::now() - dragged_at.replace(f64::NEG_INFINITY) < TAP_AFTER_DRAG_MS;
            let is_touch = event.pointer_type() == "touch";
            let click_self = after_drag || (is_touch && js_sys::Date::now() - touched_at.get() < TOUCH_AGAIN_MS);
            if event.is_primary() && event.button() == 0 {
                let (pointer, start_x) = (event.pointer_id(), f64::from(event.client_x()));
                press.set(Some(Press { pointer, start_x, dragging: false, click_self }));
                // The marker rises to the finger that is put on it.
                let on_marker = target.is_some_and(|target| target.closest(".tab--active").ok().flatten().is_some());
                if let Some(row) = row.filter(|_| on_marker && !reduced_motion()) {
                    glide.borrow_mut().held = true;
                    place(&row, &glide, true);
                }
            }
        })
    });
    // Comes right after `pointerdown`.
    listen("touchstart", false, {
        let press = press.clone();
        Box::new(move |event| {
            if event.cancelable() && press.get().is_some_and(|press| press.click_self) {
                event.prevent_default();
            }
        })
    });
    listen("pointermove", false, {
        let (press, glide) = (press.clone(), glide.clone());
        Box::new(move |event| {
            let Some(row) = row_of(&event) else { return };
            let event: PointerEvent = event.unchecked_into();
            let Some(mut now) = press.get().filter(|press| press.pointer == event.pointer_id()) else { return };
            // The mouse was let go outside the bar before it became a drag.
            if event.buttons() == 0 {
                press.set(None);
                glide.borrow_mut().held = false;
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
                let mut now = glide.borrow_mut();
                (now.held, now.dragged) = (true, true);
            }
            drag_to(&row, &glide, x);
        })
    });
    for name in ["pointerup", "pointercancel"] {
        let (press, dragged_at, touched_at, glide) =
            (press.clone(), dragged_at.clone(), touched_at.clone(), glide.clone());
        listen(
            name,
            false,
            Box::new(move |event| {
                let Some(row) = row_of(&event) else { return };
                let chosen = event.type_() == "pointerup";
                let event: PointerEvent = event.unchecked_into();
                let Some(last) = press.get().filter(|press| press.pointer == event.pointer_id()) else { return };
                press.set(None);
                touched_at.set(js_sys::Date::now());
                {
                    let mut now = glide.borrow_mut();
                    (now.held, now.dragged) = (false, false);
                }
                if !last.dragging {
                    let tapped = event.target().and_then(|target| target.dyn_into::<Element>().ok());
                    let tab = tapped.and_then(|target| target.closest(".tab").ok().flatten());
                    if let Some(tab) = tab.filter(|_| chosen && last.click_self) {
                        // The browser's own click, if it comes after all, is then ignored.
                        dragged_at.set(js_sys::Date::now());
                        tab.unchecked_into::<HtmlElement>().click();
                    }
                    return;
                }
                dragged_at.set(js_sys::Date::now());
                let under = if chosen { drag_to(&row, &glide, f64::from(event.client_x())) } else { None };
                match under.filter(|tab| !tab.class_list().contains("tab--active")) {
                    // The change of the tab moves the marker (`slide_marker`).
                    Some(tab) => tab.click(),
                    None => place(&row, &glide, true),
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
    let glide = StoredValue::new_local(SharedGlide::default());
    Effect::new(move |placed: Option<bool>| {
        track();
        let glide = glide.get_value();
        let Some(row) = row() else { return false };
        make_draggable(&row, &glide);
        place(&row, &glide, placed == Some(true));
        if placed == Some(true) {
            replay_fade(&row);
        }
        true
    });
    let resize = window_event_listener(leptos::ev::resize, move |_| {
        if let Some(row) = row() {
            place(&row, &glide.get_value(), false);
        }
    });
    on_cleanup(move || resize.remove());
}

#[cfg(test)]
mod tests {
    use super::{Area, Glide, LARGER_MAIN, LIFTED_S};

    const FIRST: Area = Area { left: 4.0, top: 4.0, width: 80.0, height: 50.0 };
    const LAST: Area = Area { left: 240.0, top: 4.0, width: 90.0, height: 50.0 };

    const NEXT: Area = Area { left: 86.0, top: 4.0, width: 80.0, height: 50.0 };

    /// The marker on its way between two tabs, frame by frame, with how far it is lifted.
    fn way(from: Area, to: Area) -> Vec<(Area, f64)> {
        let mut glide = Glide::default();
        glide.jump_to(from);
        glide.head_for(to);
        let mut frames = Vec::new();
        while glide.step(1.0 / 60.0) {
            frames.push((glide.area(LARGER_MAIN), glide.lift.at));
            assert!(frames.len() < 120, "it never rests");
        }
        frames
    }

    fn glide() -> Vec<(Area, f64)> {
        way(FIRST, LAST)
    }

    fn narrowest(frames: &[(Area, f64)]) -> Area {
        frames.iter().map(|(area, _)| *area).min_by(|a, b| a.width.total_cmp(&b.width)).unwrap()
    }

    #[test]
    fn the_marker_arrives_soon_and_hardly_goes_beyond() {
        let frames = glide();
        let seconds = frames.len() as f64 / 60.0;
        assert!((0.5..1.4).contains(&seconds), "{seconds}");
        let (last, lift) = frames.last().copied().unwrap();
        assert!((last.left - LAST.left).abs() < 1.0 && (last.width - LAST.width).abs() < 1.0 && lift < 0.05);
        let right = LAST.left + LAST.width + LARGER_MAIN.0;
        assert!(frames.iter().all(|(area, _)| area.left + area.width < right + 8.0));
    }

    #[test]
    fn it_is_long_and_flat_on_the_way_and_narrow_and_high_when_it_brakes() {
        let frames = glide();
        let longest = frames.iter().map(|(area, _)| area.width).fold(0.0, f64::max);
        assert!(longest > LAST.width + 2.0 * LARGER_MAIN.0, "{longest}");
        let squashed = narrowest(&frames);
        assert!((0.72..0.86).contains(&(squashed.width / LAST.width)), "{squashed:?}");
        assert!(squashed.height > LAST.height * 1.1, "{squashed:?}");
    }

    #[test]
    fn it_is_squashed_towards_where_it_goes() {
        let to_the_right = narrowest(&way(FIRST, LAST));
        assert!((to_the_right.left + to_the_right.width - LAST.left - LAST.width).abs() < 5.0, "{to_the_right:?}");
        let to_the_left = narrowest(&way(LAST, FIRST));
        assert!((to_the_left.left - FIRST.left).abs() < 5.0, "{to_the_left:?}");
    }

    #[test]
    fn a_short_way_squashes_it_less() {
        let short = narrowest(&way(FIRST, NEXT)).width / NEXT.width;
        assert!((0.88..0.98).contains(&short), "{short}");
    }

    #[test]
    fn it_is_a_drop_on_the_way_only() {
        let frames = glide();
        let on_the_way = frames[(LIFTED_S * 60.0) as usize - 3];
        assert!(on_the_way.1 > 0.9 && on_the_way.0.height > FIRST.height + 5.0);
    }

    #[test]
    fn it_stays_lifted_while_held() {
        let mut glide = Glide::default();
        glide.jump_to(FIRST);
        glide.held = true;
        assert!((0..200).all(|_| glide.step(1.0 / 60.0)));
        assert!(glide.lift.at > 0.95);
    }
}
