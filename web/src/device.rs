//! What a device remembers: which household it belongs to, the token for the
//! data repository (local storage) and the household key (IndexedDB, stored
//! as a non-extractable CryptoKey: usable, but not readable). Same keys and
//! layout as the TypeScript app had, so devices stay logged in.

use std::collections::BTreeMap;

use js_sys::{Object, Reflect};
use mahlzeiten_core::links::DeviceAccess;
use mahlzeiten_core::storage::crypto::PublicJwk;
use mahlzeiten_core::validation::is_hex_id;
use serde_json::Value;
use wasm_bindgen::JsCast;
use web_sys::CryptoKey;

use crate::browser::{load_setting, remove_setting, store_setting};
use crate::idb::KeyValueDb;

const ACCESS_KEY: &str = "meal-plan-app:access";
const REVISION_PREFIX: &str = "meal-plan-app:revision:";
const REGISTRY_KEY: &str = "meal-plan-app:registry";
const SIGNING_KEYS: &str = "meal-plan-app:signing-keys";

pub fn load_access() -> Option<DeviceAccess> {
    let raw: Value = serde_json::from_str(&load_setting(ACCESS_KEY)?).ok()?;
    let household_id = raw["householdId"].as_str().filter(|id| is_hex_id(id))?;
    let token = raw["token"].as_str()?;
    Some(DeviceAccess { household_id: household_id.to_owned(), token: token.to_owned() })
}

pub fn store_access(access: &DeviceAccess) {
    let value = serde_json::json!({ "householdId": access.household_id, "token": access.token });
    store_setting(ACCESS_KEY, &value.to_string());
}

pub fn clear_access() {
    remove_setting(ACCESS_KEY);
}

// What this device has seen, to notice files that were reset or forged later.

/// The highest revision of the household's plan this device has seen. Bound
/// to the key's salt: a household set up anew starts counting again.
pub fn load_seen_revision(household_id: &str, salt: &str) -> u64 {
    let Some(raw) = load_setting(&format!("{REVISION_PREFIX}{household_id}")) else { return 0 };
    let Ok(raw) = serde_json::from_str::<Value>(&raw) else { return 0 };
    if raw["salt"].as_str() == Some(salt) { raw["revision"].as_u64().unwrap_or(0) } else { 0 }
}

pub fn store_seen_revision(household_id: &str, salt: &str, revision: u64) {
    if revision <= load_seen_revision(household_id, salt) {
        return;
    }
    let value = serde_json::json!({ "salt": salt, "revision": revision });
    // Storage full or disabled: the check is weaker, the app still works.
    store_setting(&format!("{REVISION_PREFIX}{household_id}"), &value.to_string());
}

/// The last validly signed household registry, as a fallback if the one in the repository is forged.
pub fn load_cached_registry() -> Option<String> {
    load_setting(REGISTRY_KEY)
}

pub fn store_cached_registry(text: &str) {
    store_setting(REGISTRY_KEY, text);
}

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

// Household keys in IndexedDB

const KEYS: KeyValueDb = KeyValueDb { name: "meal-plan-app", store: "keys", key_path: Some("householdId") };

#[derive(Clone)]
pub struct StoredKey {
    /// Salt the key was derived with; a new passphrase means a new salt.
    pub salt: String,
    pub key: CryptoKey,
}

/// Without IndexedDB the passphrase is asked each time.
pub async fn store_key(household_id: &str, salt: &str, key: &CryptoKey) {
    let entry = Object::new();
    let _ = Reflect::set(&entry, &"householdId".into(), &household_id.into());
    let _ = Reflect::set(&entry, &"salt".into(), &salt.into());
    let _ = Reflect::set(&entry, &"key".into(), key);
    let _ = KEYS.put(household_id, &entry).await;
}

pub async fn load_key(household_id: &str) -> Option<StoredKey> {
    let entry = KEYS.get(household_id).await.ok()?;
    let salt = Reflect::get(&entry, &"salt".into()).ok()?.as_string()?;
    let key = Reflect::get(&entry, &"key".into()).ok()?.dyn_into::<CryptoKey>().ok()?;
    Some(StoredKey { salt, key })
}

pub async fn clear_key(household_id: &str) {
    let _ = KEYS.delete(household_id).await;
}
