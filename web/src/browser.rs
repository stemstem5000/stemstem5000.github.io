//! Helpers around browser APIs: the shared ones come from `spaces-web`, so
//! both sides use the same unsaved-work flag and storage; here only what the
//! meal planner needs on top.

use js_sys::{Array, Date, Object};
use mahlzeiten_core::IsoDate;
use mahlzeiten_core::dates::iso_date;
pub use spaces_web::browser::*;

/// Today in the device's time zone.
pub fn local_today() -> IsoDate {
    let now = Date::new_0();
    iso_date(i64::from(now.get_full_year()), i64::from(now.get_month()) + 1, i64::from(now.get_date()))
}

/// A random number for the suggestion (any 32-bit value).
pub fn random_seed() -> u32 {
    (js_sys::Math::random() * 4_294_967_296.0) as u32
}

/// Compares names as German readers expect («Älplermagronen» next to «Apfel»).
pub fn compare_names(a: &str, b: &str) -> std::cmp::Ordering {
    js_sys::JsString::from(a).locale_compare(b, &Array::of1(&"de".into()), &Object::new()).cmp(&0)
}

/// Lower case for searching, as JavaScript does it.
pub fn search_text(text: &str) -> String {
    text.to_lowercase()
}
