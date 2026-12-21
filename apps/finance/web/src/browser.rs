//! Small helpers around browser APIs: clock, number formatting, dialogs.

use std::cell::Cell;

use finanzapp_core::CalendarDate;
use js_sys::{Array, Date, Function, Intl, Object, Reflect};
use wasm_bindgen::{JsCast, JsValue};

pub fn window() -> web_sys::Window {
    web_sys::window().expect("running in a browser")
}

/// Today's month in local time, as "today" for the calculation.
pub fn today() -> CalendarDate {
    let now = Date::new_0();
    CalendarDate::new(now.get_full_year() as i32, now.get_month() + 1)
}

/// The current moment as ISO 8601 in UTC, e.g. `2026-12-14T10:00:00.000Z`.
pub fn now_iso() -> String {
    Date::new_0().to_iso_string().into()
}

/// Scrolls to the input with the given `data-path` and focuses it; false if there is none.
pub fn focus_field(path: &str) -> bool {
    let selector = format!("[data-path=\"{}\"]", path.replace('\\', "\\\\").replace('"', "\\\""));
    let Some(element) = window().document().and_then(|d| d.query_selector(&selector).ok().flatten()) else {
        return false;
    };
    // A field inside a folded section shows only once the section is open.
    if let Ok(Some(folded)) = element.closest("details:not([open])") {
        let _ = folded.set_attribute("open", "");
    }
    let call = |method: &str, argument: JsValue| {
        if let Ok(function) = Reflect::get(&element, &method.into()).and_then(|f| f.dyn_into::<Function>()) {
            let _ = function.call1(&element, &argument);
        }
    };
    call("focus", options(&[("preventScroll", true.into())]).into());
    call("scrollIntoView", options(&[("block", "center".into()), ("behavior", "smooth".into())]).into());
    true
}

/// Calls a popover method; browsers without popovers show the text on the page anyway.
fn call_popover(popover: &web_sys::Element, method: &str) {
    if let Ok(function) = Reflect::get(popover, &method.into()).and_then(|f| f.dyn_into::<Function>()) {
        let _ = function.call0(popover); // throws if it is in that state already
    }
}

pub fn show_popover(popover: &web_sys::Element) {
    call_popover(popover, "showPopover");
}

pub fn hide_popover(popover: &web_sys::Element) {
    call_popover(popover, "hidePopover");
}

/// Puts a popover below its button, or above it in the lower part of the window, within the edges.
pub fn place_popover(button: &web_sys::Element, popover: &web_sys::Element) {
    const WIDTH: f64 = 320.0;
    const MARGIN: f64 = 12.0;
    const GAP: f64 = 6.0;
    let size = |value: Result<JsValue, JsValue>| value.ok().and_then(|v| v.as_f64()).unwrap_or(0.0);
    let (window_width, window_height) = (size(window().inner_width()), size(window().inner_height()));
    let rect = button.get_bounding_client_rect();
    let width = WIDTH.min(window_width - 2.0 * MARGIN);
    let left = (rect.left() - MARGIN).min(window_width - width - MARGIN).max(MARGIN);
    let vertical = if rect.bottom() > window_height * 0.55 {
        format!("top: auto; bottom: {}px", window_height - rect.top() + GAP)
    } else {
        format!("top: {}px; bottom: auto", rect.bottom() + GAP)
    };
    let _ = popover.set_attribute("style", &format!("width: {width}px; left: {left}px; {vertical}"));
}

pub fn confirm(message: &str) -> bool {
    window().confirm_with_message(message).unwrap_or(false)
}

/// A readable message for an error thrown by a browser API.
pub fn describe_js_error(error: &JsValue) -> String {
    if let Some(text) = error.as_string() {
        return text;
    }
    let field = |key: &str| Reflect::get(error, &key.into()).ok().and_then(|v| v.as_string());
    match (field("name"), field("message")) {
        (Some(name), Some(message)) => format!("{name}: {message}"),
        (_, Some(message)) => message,
        _ => format!("{error:?}"),
    }
}

// ---------------------------------------------------------------------------
// Formatting with the browser's Intl, so numbers look like everywhere else in de-CH.

fn options(pairs: &[(&str, JsValue)]) -> Object {
    let object = Object::new();
    for (key, value) in pairs {
        Reflect::set(&object, &(*key).into(), value).expect("plain object");
    }
    object
}

fn locales() -> Array {
    Array::of1(&"de-CH".into())
}

thread_local! {
    static CHF: Function = Intl::NumberFormat::new(&locales(), &options(&[
        ("style", "currency".into()), ("currency", "CHF".into()), ("maximumFractionDigits", 0.into()),
    ])).format();
    static AMOUNT: Function = Intl::NumberFormat::new(&locales(), &options(&[
        ("maximumFractionDigits", 0.into()),
    ])).format();
    static SIGNED_AMOUNT: Function = Intl::NumberFormat::new(&locales(), &options(&[
        ("maximumFractionDigits", 0.into()), ("signDisplay", "exceptZero".into()),
    ])).format();
    static COMPACT: Function = Intl::NumberFormat::new(&locales(), &options(&[
        ("notation", "compact".into()), ("maximumFractionDigits", 1.into()),
    ])).format();
    static PERCENT: Function = Intl::NumberFormat::new(&locales(), &options(&[
        ("style", "percent".into()), ("maximumFractionDigits", 1.into()),
    ])).format();
    static DATE_TIME: Function = Intl::DateTimeFormat::new(&locales(), &options(&[
        ("dateStyle", "medium".into()), ("timeStyle", "short".into()),
    ])).format();
}

fn apply(format: &'static std::thread::LocalKey<Function>, value: JsValue) -> String {
    format.with(|f| f.call1(&JsValue::NULL, &value).ok().and_then(|v| v.as_string()).unwrap_or_default())
}

pub fn format_chf(value: f64) -> String {
    apply(&CHF, value.into())
}

/// Whole francs without the currency, for tables whose caption says «in CHF».
pub fn format_amount(value: f64) -> String {
    apply(&AMOUNT, value.into())
}

/// Like [`format_amount`], with a sign: `+1’200`, `−300`, `0`.
pub fn format_signed_amount(value: f64) -> String {
    apply(&SIGNED_AMOUNT, value.into())
}

pub fn format_compact(value: f64) -> String {
    apply(&COMPACT, value.into())
}

pub fn format_percent(value: f64) -> String {
    apply(&PERCENT, value.into())
}

pub fn format_date_time(iso: &str) -> String {
    apply(&DATE_TIME, Date::new(&iso.into()).into())
}

// ---------------------------------------------------------------------------
// Warning before leaving the page with unsaved work.

thread_local! {
    static UNSAVED_WORK: Cell<bool> = const { Cell::new(false) };
}

/// Sets whether closing the tab should ask first.
pub fn set_unsaved_work(unsaved: bool) {
    UNSAVED_WORK.with(|flag| flag.set(unsaved));
}

/// Installs the one `beforeunload` handler of the page.
pub fn install_unload_warning() {
    let handler = wasm_bindgen::closure::Closure::<dyn Fn(web_sys::BeforeUnloadEvent)>::new(
        |event: web_sys::BeforeUnloadEvent| {
            if UNSAVED_WORK.with(Cell::get) {
                event.prevent_default();
            }
        },
    );
    window().add_event_listener_with_callback("beforeunload", handler.as_ref().unchecked_ref()).expect("listener");
    handler.forget(); // lives as long as the page
}

fn local_storage() -> Option<web_sys::Storage> {
    window().local_storage().ok().flatten()
}

pub fn load_setting(key: &str) -> Option<String> {
    local_storage()?.get_item(key).ok()?
}

pub fn store_setting(key: &str, value: &str) {
    if let Some(storage) = local_storage() {
        let _ = storage.set_item(key, value); // not remembered; fine
    }
}
