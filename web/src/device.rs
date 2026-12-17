//! What the meal planner remembers beyond what `spaces-web` keeps for every
//! space: the signing keys of households as this device first saw them.

use std::collections::BTreeMap;

use mahlzeiten_core::storage::crypto::PublicJwk;
use serde_json::Value;

use crate::browser::{load_setting, store_setting};

const SIGNING_KEYS: &str = "meal-plan-app:signing-keys";

// Signing keys of the households, as this device first saw them: a key file replaced later does not change them.

/// Each pin is a JWK object, or its JSON text as the TypeScript app stored it.
pub fn load_key_pins() -> BTreeMap<String, PublicJwk> {
    let Some(pins) = load_setting(SIGNING_KEYS).and_then(|t| serde_json::from_str::<BTreeMap<String, Value>>(&t).ok())
    else {
        return BTreeMap::new();
    };
    pins.into_iter()
        .filter_map(|(household, pin)| {
            let jwk = match pin {
                Value::String(text) => serde_json::from_str(&text).ok()?,
                other => serde_json::from_value(other).ok()?,
            };
            Some((household, jwk))
        })
        .collect()
}

pub fn store_key_pin(household_id: &str, key: &PublicJwk) {
    let mut pins = load_key_pins();
    if pins.contains_key(household_id) {
        return;
    }
    pins.insert(household_id.to_owned(), key.clone());
    store_setting(SIGNING_KEYS, &serde_json::to_string(&pins).unwrap_or_default());
}
