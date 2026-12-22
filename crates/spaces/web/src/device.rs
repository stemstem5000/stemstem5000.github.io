//! What a device remembers about its spaces: the list with tokens (local
//! storage), the key of each space (IndexedDB, stored as a non-extractable
//! CryptoKey: usable, but not readable), the newest revision seen, who uses the
//! device and when its token expires. Keys and layout are those of the first app, so devices stay
//! logged in.

use std::collections::BTreeMap;

use js_sys::{Object, Reflect};
use spaces_core::device::SpaceList;
use spaces_core::links::{AccessGrant, EXPIRY_WARNING_DAYS, MAX_PERSON_NAME, days_until};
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

/// The person's own token, from their access link: it opens their account.
const OWN_TOKEN_KEY: &str = "spaces:token";
/// A token of earlier versions: from an access link, or from an invitation (then the inviter's).
const ACCESS_KEY: &str = "spaces:access";

/// The token from the person's own access link; only it counts for the account.
pub fn load_own_access() -> Option<String> {
    load_setting(OWN_TOKEN_KEY).filter(|t| !t.trim().is_empty())
}

/// The token this device reads and writes with: its own, else one of earlier versions.
pub fn load_access() -> Option<String> {
    load_own_access().or_else(|| {
        load_setting(ACCESS_KEY)
            .filter(|t| !t.trim().is_empty())
            .or_else(|| load_spaces().spaces.into_iter().map(|s| s.token).find(|t| !t.is_empty()))
    })
}

/// Like [`load_access`], for any app (without taking over the storage of earlier versions).
pub fn load_access_of(app: &SpaceApp) -> Option<String> {
    load_own_access().or_else(|| {
        load_setting(ACCESS_KEY)
            .filter(|t| !t.trim().is_empty())
            .or_else(|| known_spaces(app).spaces.into_iter().map(|s| s.token).find(|t| !t.is_empty()))
    })
}

/// A token of an invitation from before accounts.
pub fn store_access(token: &str) {
    store_setting(ACCESS_KEY, token.trim());
}

/// Forgets the person's own token, e.g. one a failed sign-in by name just stored.
pub fn clear_own_access() {
    remove_setting(OWN_TOKEN_KEY);
}

pub fn clear_access() {
    remove_setting(ACCESS_KEY);
    remove_setting(OWN_TOKEN_KEY);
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

// Who uses this device, and when its tokens expire. Shared by all apps.

const PERSON_KEY: &str = "spaces:person";
const EXPIRY_KEY: &str = "spaces:token-expiry";

/// The name this device writes into the history with each change: the
/// signed-in user, else the name an access link of earlier versions gave; empty if none.
pub fn load_person() -> String {
    crate::account::signed_in_user().or_else(|| load_setting(PERSON_KEY)).unwrap_or_default()
}

/// The name the person's access link suggests as username; empty if none.
pub fn suggested_username() -> String {
    load_setting(PERSON_KEY).unwrap_or_default()
}

pub fn store_person(name: &str) {
    let name: String = name.trim().chars().take(MAX_PERSON_NAME).collect();
    if name.is_empty() {
        remove_setting(PERSON_KEY);
    } else {
        store_setting(PERSON_KEY, &name);
    }
}

/// Expiry days by the token's last characters: enough to tell this device's few tokens apart.
fn expiries() -> BTreeMap<String, String> {
    load_setting(EXPIRY_KEY).and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default()
}

fn token_tag(token: &str) -> String {
    let token = token.trim();
    token.chars().skip(token.chars().count().saturating_sub(8)).collect()
}

/// The day the token expires (`YYYY-MM-DD`), if a link told this device.
pub fn token_expiry(token: &str) -> Option<String> {
    expiries().remove(&token_tag(token))
}

pub fn store_token_expiry(token: &str, expires: &str) {
    let mut all = expiries();
    all.insert(token_tag(token), expires.to_owned());
    store_setting(EXPIRY_KEY, &serde_json::to_string(&all).unwrap_or_default());
}

/// Takes over the person's access link: their token, when it expires and whom it is for.
pub fn store_grant(grant: &AccessGrant) {
    store_setting(OWN_TOKEN_KEY, grant.token.trim());
    if let Some(expires) = &grant.expires {
        store_token_expiry(&grant.token, expires);
    }
    if let Some(name) = &grant.name {
        store_person(name);
    }
}

/// The soonest expiry among the tokens this device uses, as day and days from
/// `today`; None if no access link told this device.
pub fn access_expiry(today: &str) -> Option<(String, i64)> {
    let mut tokens: Vec<String> = load_access().into_iter().collect();
    tokens.extend(load_spaces().spaces.into_iter().map(|s| s.token).filter(|t| !t.is_empty()));
    tokens
        .iter()
        .filter_map(|t| token_expiry(t))
        .filter_map(|day| Some((day.clone(), days_until(&day, today)?)))
        .min_by_key(|(_, days)| *days)
}

/// Like [`access_expiry`], only if it is near or past.
pub fn expiring_access(today: &str) -> Option<(String, i64)> {
    access_expiry(today).filter(|(_, days)| *days <= EXPIRY_WARNING_DAYS)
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

// The key an invitation brought, until the space opened with it.

fn invite_key_key(space_id: &str) -> String {
    app().key(&format!("invite-key:{space_id}"))
}

pub fn store_invite_key(space_id: &str, raw: &[u8]) {
    store_setting(&invite_key_key(space_id), &spaces_core::encoding::bytes_to_base64(raw));
}

pub fn load_invite_key(space_id: &str) -> Option<Vec<u8>> {
    load_setting(&invite_key_key(space_id)).and_then(|k| spaces_core::encoding::base64_to_bytes(&k))
}

pub fn clear_invite_key(space_id: &str) {
    remove_setting(&invite_key_key(space_id));
}
