//! Helpers around browser APIs, shared by all apps (`spaces-web`).

use js_sys::Uint8Array;
use spaces_core::encoding::hex;
pub use spaces_web::browser::*;

/// The day on this device.
pub fn local_today() -> String {
    let now = js_sys::Date::new_0();
    format!("{:04}-{:02}-{:02}", now.get_full_year(), now.get_month() + 1, now.get_date())
}

/// A random id, so two devices adding something at the same time never pick the same one.
pub fn random_id() -> String {
    let bytes = Uint8Array::new_with_length(8);
    window().crypto().and_then(|c| c.get_random_values_with_array_buffer_view(&bytes)).expect("random numbers");
    hex(&bytes.to_vec())
}
