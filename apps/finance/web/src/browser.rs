//! Small helpers around browser APIs: clock, number formatting, dialogs.

use finanzapp_core::CalendarDate;
use finanzapp_core::market::parse_price;
use js_sys::{Array, Date, Function, Intl, Object, Reflect};
use spaces_core::lang::tr;
use wasm_bindgen::{JsCast, JsValue};
use wasm_bindgen_futures::JsFuture;

pub fn window() -> web_sys::Window {
    web_sys::window().expect("running in a browser")
}

/// Today's date in local time, as "today" for the calculation.
pub fn today() -> CalendarDate {
    let now = Date::new_0();
    CalendarDate::new(now.get_full_year() as i32, now.get_month() + 1, now.get_date())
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
    let call = |method: &str, argument: JsValue| {
        if let Ok(function) = Reflect::get(&element, &method.into()).and_then(|f| f.dyn_into::<Function>()) {
            let _ = function.call1(&element, &argument);
        }
    };
    call("focus", options(&[("preventScroll", true.into())]).into());
    call("scrollIntoView", options(&[("block", "center".into()), ("behavior", "smooth".into())]).into());
    true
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

/// The price of a coin in francs right now, from Coinbase. The request says which coin, nothing
/// about the plan. The error is a message for the page.
pub async fn fetch_coin_price(symbol: &str) -> Result<f64, &'static str> {
    let offline = tr("Coinbase ist nicht erreichbar. Bist du online?", "Coinbase cannot be reached. Are you online?");
    let unknown = tr("Coinbase liefert gerade keinen Kurs.", "Coinbase does not have a price at the moment.");
    let init = web_sys::RequestInit::new();
    init.set_credentials(web_sys::RequestCredentials::Omit);
    let url = format!("https://api.coinbase.com/v2/prices/{symbol}-CHF/spot");
    let response = JsFuture::from(window().fetch_with_str_and_init(&url, &init)).await.map_err(|_| offline)?;
    let response: web_sys::Response = response.unchecked_into();
    let text = JsFuture::from(response.text().map_err(|_| unknown)?).await.map_err(|_| offline)?;
    text.as_string().as_deref().and_then(parse_price).ok_or(unknown)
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
    // «Mio.» or “M”; the numbers themselves are Swiss in both languages.
    static COMPACT: Function = Intl::NumberFormat::new(&Array::of1(&spaces_core::lang::tr("de-CH", "en-CH").into()), &options(&[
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

/// Costs per year, where hundredths count: `0.22%`.
pub fn format_costs(value: f64) -> String {
    format!("{}%", (value * 1e4).round() / 1e2)
}

/// A price per unit, with decimals where the whole francs say little: `42’700`, `0.040431`.
pub fn format_price(value: f64) -> String {
    if value >= 100.0 { format_amount(value) } else { format!("{value}") }
}

/// For figures that are rough anyway: `31%`.
pub fn format_whole_percent(value: f64) -> String {
    format_percent((value * 100.0).round() / 100.0)
}

pub fn format_date_time(iso: &str) -> String {
    apply(&DATE_TIME, Date::new(&iso.into()).into())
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

// ---------------------------------------------------------------------------
// Warning before leaving the page with unsaved work: one flag for the local and the shared editor.
pub use spaces_web::browser::{install_unload_warning, set_unsaved_work};
