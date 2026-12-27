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

use crate::account::noted_apps;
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

/// Forgets the tokens the person's own one has replaced, in every app used on
/// this device: they were kept with the spaces and by earlier versions.
pub fn drop_old_tokens() {
    let Some(own) = load_own_access().map(|t| t.trim().to_owned()) else { return };
    remove_setting(ACCESS_KEY);
    for (prefix, _) in noted_apps() {
        let key = format!("{prefix}:spaces");
        let Some(text) = load_setting(&key) else { continue };
        let mut list = SpaceList::load(Some(&text), None);
        if list.use_token(&own) {
            store_setting(&key, &list.to_json());
        }
    }
    let mut days = expiries();
    let before = days.len();
    days.retain(|tag, _| *tag == token_tag(&own));
    if days.len() != before {
        store_setting(EXPIRY_KEY, &serde_json::to_string(&days).unwrap_or_default());
    }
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

fn revision_key(app: &SpaceApp, space_id: &str) -> String {
    app.key(&format!("revision:{space_id}"))
}

/// The highest revision of the space this device has seen. Bound to the
/// key's salt: a space set up anew starts counting again.
pub fn load_seen_revision(space_id: &str, salt: &str) -> u64 {
    load_seen_revision_of(app(), space_id, salt)
}

/// The same for a space of any app.
pub fn load_seen_revision_of(app: &SpaceApp, space_id: &str, salt: &str) -> u64 {
    load_last_seen(app, space_id).filter(|(seen, _)| seen == salt).map_or(0, |(_, revision)| revision)
}

/// The salt and the highest revision of the space this device has seen.
pub fn load_last_seen(app: &SpaceApp, space_id: &str) -> Option<(String, u64)> {
    let raw: serde_json::Value = serde_json::from_str(&load_setting(&revision_key(app, space_id))?).ok()?;
    Some((raw["salt"].as_str()?.to_owned(), raw["revision"].as_u64()?))
}

pub fn store_seen_revision(space_id: &str, salt: &str, revision: u64) {
    if revision <= load_seen_revision(space_id, salt) {
        return;
    }
    let value = serde_json::json!({ "salt": salt, "revision": revision });
    // Storage full or disabled: the check is weaker, the app still works.
    store_setting(&revision_key(app(), space_id), &value.to_string());
}

// Which saves were made on this device. Shared by all apps: Kochen and
// Einkaufen open the same spaces.

const EDITORS_KEY: &str = "spaces:editors";
/// Every opening of a space that saves something adds one; the oldest go.
const MAX_EDITORS: usize = 100;

fn own_editors() -> Vec<String> {
    load_setting(EDITORS_KEY).and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default()
}

/// Remembers an editor (`EditStamp::editor`) of this device, before it saves.
pub fn note_editor(editor: &str) {
    let mut editors = own_editors();
    if editor.is_empty() || editors.last().is_some_and(|e| e == editor) {
        return;
    }
    editors.retain(|e| e != editor);
    editors.push(editor.to_owned());
    let too_many = editors.len().saturating_sub(MAX_EDITORS);
    editors.drain(..too_many);
    store_setting(EDITORS_KEY, &serde_json::to_string(&editors).unwrap_or_default());
}

pub fn is_own_editor(editor: &str) -> bool {
    own_editors().iter().any(|e| e == editor)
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
    } else {
        // Without an end: an earlier date for the same token no longer counts.
        let mut all = expiries();
        if all.remove(&token_tag(&grant.token)).is_some() {
            store_setting(EXPIRY_KEY, &serde_json::to_string(&all).unwrap_or_default());
        }
    }
    if let Some(name) = &grant.name {
        store_person(name);
    }
}

/// When this device's access expires, as day and days from `today`; None for
/// one without an end. A new access replaces the spaces' older tokens.
pub fn access_expiry(today: &str) -> Option<(String, i64)> {
    let day = token_expiry(&load_access()?)?;
    let days = days_until(&day, today)?;
    Some((day, days))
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
