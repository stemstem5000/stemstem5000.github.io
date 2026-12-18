//! What a device remembers about its spaces: the list with tokens (local
//! storage), the key of each space (IndexedDB, stored as a non-extractable
//! CryptoKey: usable, but not readable), the newest revision seen and the last
//! valid registry. Keys and layout are those of the first app, so devices stay
//! logged in.

use js_sys::{Object, Reflect};
use spaces_core::device::SpaceList;
use wasm_bindgen::JsCast;
use web_sys::CryptoKey;

use crate::browser::{load_setting, remove_setting, store_setting};
use crate::config::{SpaceApp, app};
use crate::idb::KeyValueDb;

// The list of spaces

/// The spaces this device knows; takes over the single access of earlier versions.
pub fn load_spaces() -> SpaceList {
    let (list_key, legacy_key) = (app().key("spaces"), app().key("access"));
    let list = SpaceList::load(load_setting(&list_key).as_deref(), load_setting(&legacy_key).as_deref());
    if load_setting(&legacy_key).is_some() && store_setting(&list_key, &list.to_json()) {
        remove_setting(&legacy_key);
    }
    list
}

/// The spaces of any app on this device, read only (e.g. for the overview on the home screen).
pub fn known_spaces(app: &SpaceApp) -> SpaceList {
    SpaceList::load(load_setting(&app.key("spaces")).as_deref(), load_setting(&app.key("access")).as_deref())
}

pub fn store_spaces(list: &SpaceList) {
    store_setting(&app().key("spaces"), &list.to_json());
}

// Access: the person's token for the data repository. All apps run on the
// same site, so they share it: one access link sets up every app.

const ACCESS_KEY: &str = "spaces:access";

/// The token of this device: from an access link, or else from an invitation to one of its spaces.
pub fn load_access() -> Option<String> {
    load_setting(ACCESS_KEY)
        .filter(|t| !t.trim().is_empty())
        .or_else(|| load_spaces().spaces.into_iter().map(|s| s.token).find(|t| !t.is_empty()))
}

/// Like [`load_access`], for any app (without taking over the storage of earlier versions).
pub fn load_access_of(app: &SpaceApp) -> Option<String> {
    load_setting(ACCESS_KEY)
        .filter(|t| !t.trim().is_empty())
        .or_else(|| known_spaces(app).spaces.into_iter().map(|s| s.token).find(|t| !t.is_empty()))
}

pub fn store_access(token: &str) {
    store_setting(ACCESS_KEY, token.trim());
}

pub fn clear_access() {
    remove_setting(ACCESS_KEY);
}

// What this device has seen, to notice files that were reset or forged later.

fn revision_key(space_id: &str) -> String {
    app().key(&format!("revision:{space_id}"))
}

/// The highest revision of the space this device has seen. Bound to the
/// key's salt: a space set up anew starts counting again.
pub fn load_seen_revision(space_id: &str, salt: &str) -> u64 {
    let Some(raw) = load_setting(&revision_key(space_id)) else { return 0 };
    let Ok(raw) = serde_json::from_str::<serde_json::Value>(&raw) else { return 0 };
    if raw["salt"].as_str() == Some(salt) { raw["revision"].as_u64().unwrap_or(0) } else { 0 }
}

pub fn store_seen_revision(space_id: &str, salt: &str, revision: u64) {
    if revision <= load_seen_revision(space_id, salt) {
        return;
    }
    let value = serde_json::json!({ "salt": salt, "revision": revision });
    // Storage full or disabled: the check is weaker, the app still works.
    store_setting(&revision_key(space_id), &value.to_string());
}

/// The last validly signed registry, as a fallback if the one in the repository is forged.
pub fn load_cached_registry() -> Option<String> {
    load_setting(&app().key("registry"))
}

pub fn store_cached_registry(text: &str) {
    store_setting(&app().key("registry"), text);
}

// Keys of the spaces in IndexedDB

fn keys() -> KeyValueDb {
    KeyValueDb { name: app().storage_prefix, store: "keys", key_path: Some("householdId") }
}

#[derive(Clone)]
pub struct StoredKey {
    /// Salt the key was derived with; a new passphrase means a new salt.
    pub salt: String,
    pub key: CryptoKey,
}

/// Without IndexedDB the passphrase is asked each time.
pub async fn store_key(space_id: &str, salt: &str, key: &CryptoKey) {
    let entry = Object::new();
    let _ = Reflect::set(&entry, &"householdId".into(), &space_id.into());
    let _ = Reflect::set(&entry, &"salt".into(), &salt.into());
    let _ = Reflect::set(&entry, &"key".into(), key);
    let _ = keys().put(space_id, &entry).await;
}

pub async fn load_key(space_id: &str) -> Option<StoredKey> {
    let entry = keys().get(space_id).await.ok()?;
    let salt = Reflect::get(&entry, &"salt".into()).ok()?.as_string()?;
    let key = Reflect::get(&entry, &"key".into()).ok()?.dyn_into::<CryptoKey>().ok()?;
    Some(StoredKey { salt, key })
}

pub async fn clear_key(space_id: &str) {
    let _ = keys().delete(space_id).await;
}
