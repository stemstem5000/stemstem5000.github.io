//! Small helpers around browser APIs, shared by the apps: clock, dialogs, local storage, clipboard, page events.

use std::cell::Cell;
use std::time::Duration;

use js_sys::{Array, Date, Function, Intl, Object, Promise, Reflect};
use leptos::prelude::{RwSignal, Set, on_cleanup, set_interval_with_handle, set_timeout};
use wasm_bindgen::closure::Closure;
use wasm_bindgen::{JsCast, JsValue};
use wasm_bindgen_futures::JsFuture;

pub fn window() -> web_sys::Window {
    web_sys::window().expect("running in a browser")
}

pub fn document() -> web_sys::Document {
    window().document().expect("document")
}

/// The current moment as ISO 8601 in UTC, e.g. `2026-12-14T10:00:00.000Z`.
pub fn now_iso() -> String {
    Date::new_0().to_iso_string().into()
}

pub fn now_millis() -> f64 {
    Date::now()
}

pub fn confirm(message: &str) -> bool {
    window().confirm_with_message(message).unwrap_or(false)
}

pub fn alert(message: &str) {
    let _ = window().alert_with_message(message);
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

pub fn scroll_to_top() {
    window().scroll_to_with_x_and_y(0.0, 0.0);
}

/// The address of the app without fragment, e.g. for invite links.
pub fn app_url() -> String {
    let location = window().location();
    format!("{}{}", location.origin().unwrap_or_default(), location.pathname().unwrap_or_default())
}

/// The address of the hub, on the same site.
pub fn hub_url() -> String {
    format!("{}/", window().location().origin().unwrap_or_default())
}

pub fn location_hash() -> String {
    window().location().hash().unwrap_or_default()
}

/// Replaces the address without reloading, e.g. to remove a secret from the address bar.
pub fn replace_url(url: &str) {
    let _ = window().history().and_then(|h| h.replace_state_with_url(&JsValue::NULL, "", Some(url)));
}

pub fn is_visible() -> bool {
    document().visibility_state() == web_sys::VisibilityState::Visible
}

/// A notice that only informs goes away by itself after this many seconds.
const NOTICE_SECONDS: u32 = 10;

/// For an effect that tracks `notice`: takes the notice away after a moment. Only time in
/// front counts, so what happened while the app was in the background can still be read.
pub fn clear_after_a_moment<T: Send + Sync + 'static>(notice: RwSignal<Option<T>>) {
    let seen = Cell::new(0);
    let tick = move || {
        if is_visible() {
            seen.set(seen.get() + 1);
        }
        if seen.get() >= NOTICE_SECONDS {
            notice.set(None);
        }
    };
    if let Ok(handle) = set_interval_with_handle(tick, Duration::from_secs(1)) {
        on_cleanup(move || handle.clear());
    }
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

pub fn get(target: &JsValue, key: &str) -> JsValue {
    Reflect::get(target, &key.into()).unwrap_or(JsValue::UNDEFINED)
}

/// A plain JavaScript object from JSON.
pub fn js_object(value: &serde_json::Value) -> Object {
    js_sys::JSON::parse(&value.to_string()).expect("valid JSON").unchecked_into()
}

/// Calls `target.method(...args)` and awaits the result if it is a promise.
pub async fn call(target: &JsValue, method: &str, args: &[JsValue]) -> Result<JsValue, JsValue> {
    let function: Function = get(target, method)
        .dyn_into()
        .map_err(|_| JsValue::from_str(&format!("{method} wird von diesem Browser nicht unterstützt")))?;
    let result = function.apply(target, &args.iter().collect::<Array>())?;
    match result.dyn_into::<Promise>() {
        Ok(promise) => JsFuture::from(promise).await,
        Err(value) => Ok(value),
    }
}

pub async fn copy_to_clipboard(text: &str) -> bool {
    let clipboard = window().navigator().clipboard();
    JsFuture::from(clipboard.write_text(text)).await.is_ok()
}

pub fn can_share() -> bool {
    get(&window().navigator().into(), "share").is_function()
}

/// Opens the system's share sheet. Err(true) if the user closed it, Err(false) if sharing is not possible.
pub async fn share(title: &str, text: Option<&str>, url: &str) -> Result<(), bool> {
    if !can_share() {
        return Err(false);
    }
    let mut data = serde_json::json!({ "title": title, "url": url });
    if let Some(text) = text {
        data["text"] = text.into();
    }
    match call(&window().navigator().into(), "share", &[js_object(&data).into()]).await {
        Ok(_) => Ok(()),
        Err(error) => Err(get(&error, "name").as_string().as_deref() == Some("AbortError")),
    }
}

// ---------------------------------------------------------------------------
// Small preferences in the browser's local storage.

fn local_storage() -> Option<web_sys::Storage> {
    window().local_storage().ok().flatten()
}

pub fn load_setting(key: &str) -> Option<String> {
    local_storage()?.get_item(key).ok()?
}

/// False if the value could not be stored (storage full or disabled).
pub fn store_setting(key: &str, value: &str) -> bool {
    local_storage().is_some_and(|storage| storage.set_item(key, value).is_ok())
}

pub fn remove_setting(key: &str) {
    if let Some(storage) = local_storage() {
        let _ = storage.remove_item(key);
    }
}

/// All keys in local storage that start with `prefix`.
pub fn setting_keys(prefix: &str) -> Vec<String> {
    let Some(storage) = local_storage() else { return Vec::new() };
    let count = storage.length().unwrap_or(0);
    (0..count).filter_map(|i| storage.key(i).ok().flatten()).filter(|k| k.starts_with(prefix)).collect()
}

// ---------------------------------------------------------------------------
// Formatting with the browser's Intl, as everywhere else in de-CH.

fn options(pairs: &[(&str, JsValue)]) -> Object {
    let object = Object::new();
    for (key, value) in pairs {
        Reflect::set(&object, &(*key).into(), value).expect("plain object");
    }
    object
}

thread_local! {
    static DATE_TIME: Function = Intl::DateTimeFormat::new(&Array::of1(&"de-CH".into()), &options(&[
        ("dateStyle", "medium".into()), ("timeStyle", "short".into()),
    ])).format();
}

pub fn format_date_time(iso: &str) -> String {
    let value: JsValue = Date::new(&iso.into()).into();
    DATE_TIME.with(|f| f.call1(&JsValue::NULL, &value).ok().and_then(|v| v.as_string()).unwrap_or_default())
}

/// Short form for tight spaces: the time if it is today, else day and month («17.12.»).
pub fn format_short_time(iso: &str) -> String {
    let date = Date::new(&iso.into());
    if date.get_time().is_nan() {
        return String::new();
    }
    let today = Date::new_0();
    if date.to_date_string() == today.to_date_string() {
        format!("{:02}:{:02}", date.get_hours(), date.get_minutes())
    } else {
        format!("{}.{}.", date.get_date(), date.get_month() + 1)
    }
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
    let handler = Closure::<dyn Fn(web_sys::BeforeUnloadEvent)>::new(|event: web_sys::BeforeUnloadEvent| {
        if UNSAVED_WORK.with(Cell::get) {
            event.prevent_default();
        }
    });
    window().add_event_listener_with_callback("beforeunload", handler.as_ref().unchecked_ref()).expect("listener");
    handler.forget(); // lives as long as the page
}

/// Waits this long.
pub async fn pause(duration: Duration) {
    let promise = Promise::new(&mut |resolve, _| {
        set_timeout(
            move || {
                let _ = resolve.call0(&JsValue::NULL);
            },
            duration,
        );
    });
    let _ = JsFuture::from(promise).await;
}
