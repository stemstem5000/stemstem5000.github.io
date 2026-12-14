//! One household's plan in the data repository: the file format (only the key
//! parameters are readable, the plan is encrypted), loading and saving with
//! merging, and the repair after a file was deleted, damaged or reset.

use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use super::Error;
use super::crypto::{Crypto, KdfParams, decrypt_text, encrypt_text};
use super::encoding::is_base64;
use super::store::DataStore;
use crate::merge::merge_plans;
use crate::model::MealPlan;
use crate::validation::{ValidationIssue, is_hex_id, validate_meal_plan_value};

pub const HOUSEHOLD_FORMAT: &str = "meal-plan-household";
pub const HOUSEHOLD_FORMAT_VERSION: u32 = 1;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Cipher {
    /// Always `AES-GCM`.
    pub name: String,
    pub iv: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct HouseholdFile {
    pub format: String,
    pub format_version: u32,
    pub household_id: String,
    pub kdf: KdfParams,
    pub cipher: Cipher,
    pub data: String,
}

/// What is encrypted.
#[derive(Clone, Debug, PartialEq)]
pub struct HouseholdContent {
    pub plan: MealPlan,
    pub saved_at: String,
    /// Counts up with every save. It is encrypted with the plan, so nobody
    /// without the passphrase can forge it: a device that has seen revision n
    /// rejects any file with a lower one. Files from before it was added count as 0.
    pub revision: u64,
}

pub fn household_path(household_id: &str) -> String {
    format!("households/{household_id}.json")
}

fn invalid(path: &str, message: &str) -> Error {
    Error::InvalidHouseholdFile(vec![ValidationIssue::new(path, message)])
}

pub fn parse_household_file(text: &str, expected_id: &str) -> Result<HouseholdFile, Error> {
    let raw: Value = serde_json::from_str(text).map_err(|_| invalid("", "Kein gültiges JSON"))?;
    let file: HouseholdFile =
        serde_json::from_value(raw).map_err(|e| invalid("", &format!("Ungültiges Format ({e})")))?;
    let mut issues = Vec::new();
    let mut check = |ok: bool, path: &str, message: &str| {
        if !ok {
            issues.push(ValidationIssue::new(path, message));
        }
    };
    check(file.format == HOUSEHOLD_FORMAT, "format", "Unbekanntes Format");
    check(file.format_version == HOUSEHOLD_FORMAT_VERSION, "formatVersion", "Unbekannte Version");
    check(is_hex_id(&file.household_id), "householdId", "Ungültige ID");
    check(file.kdf.name == "PBKDF2" && file.kdf.hash == "SHA-256", "kdf", "Unbekanntes Verfahren");
    check((1000..=10_000_000).contains(&file.kdf.iterations), "kdf.iterations", "Ungültige Anzahl Durchgänge");
    check(is_base64(&file.kdf.salt), "kdf.salt", "Kein base64");
    check(file.cipher.name == "AES-GCM", "cipher.name", "Unbekanntes Verfahren");
    check(is_base64(&file.cipher.iv), "cipher.iv", "Kein base64");
    check(is_base64(&file.data), "data", "Kein base64");
    if !issues.is_empty() {
        return Err(Error::InvalidHouseholdFile(issues));
    }
    if file.household_id != expected_id {
        return Err(invalid("householdId", "Gehört zu einem anderen Haushalt"));
    }
    Ok(file)
}

pub fn serialize_household_file(file: &HouseholdFile) -> String {
    format!("{}\n", serde_json::to_string_pretty(file).expect("files serialize"))
}

/// The ciphertext is bound to the household, so a file copied to another household cannot be opened there.
fn context(household_id: &str) -> String {
    format!("{HOUSEHOLD_FORMAT}:v{HOUSEHOLD_FORMAT_VERSION}:{household_id}")
}

pub async fn encrypt_household<C: Crypto>(
    crypto: &C,
    key: &C::Key,
    kdf: &KdfParams,
    household_id: &str,
    content: &HouseholdContent,
) -> Result<HouseholdFile, Error> {
    let text = json!({ "plan": content.plan, "savedAt": content.saved_at, "revision": content.revision }).to_string();
    let encrypted = encrypt_text(crypto, key, &text, &context(household_id)).await?;
    Ok(HouseholdFile {
        format: HOUSEHOLD_FORMAT.into(),
        format_version: HOUSEHOLD_FORMAT_VERSION,
        household_id: household_id.into(),
        kdf: kdf.clone(),
        cipher: Cipher { name: "AES-GCM".into(), iv: encrypted.iv },
        data: encrypted.data,
    })
}

/// Decrypts and validates; `Error::Decryption` for a wrong key, `Error::InvalidHouseholdFile` for bad content.
pub async fn decrypt_household<C: Crypto>(
    crypto: &C,
    key: &C::Key,
    file: &HouseholdFile,
) -> Result<HouseholdContent, Error> {
    let text = decrypt_text(crypto, key, &file.cipher.iv, &file.data, &context(&file.household_id)).await?;
    let mut raw: Value = serde_json::from_str(&text).map_err(|_| invalid("", "Kein gültiges JSON"))?;
    let plan = validate_meal_plan_value(raw.get_mut("plan").map(Value::take).unwrap_or(Value::Null))
        .map_err(Error::InvalidHouseholdFile)?;
    let revision = raw
        .get("revision")
        .and_then(Value::as_f64)
        .filter(|r| r.fract() == 0.0 && *r >= 0.0 && *r <= 9_007_199_254_740_991.0)
        .map_or(0, |r| r as u64);
    let saved_at = raw.get("savedAt").and_then(Value::as_str).unwrap_or("").to_owned();
    Ok(HouseholdContent { plan, saved_at, revision })
}

// Loading and saving. Saving never overwrites a change made elsewhere: on a
// conflict the latest version is loaded, both changes are merged and the
// result is saved on top.

/// A household this device can open.
#[derive(Clone, Debug)]
pub struct Household<K> {
    pub id: String,
    pub key: K,
}

/// The state last read from or written to the repository.
#[derive(Clone, Debug, PartialEq)]
pub struct Synced {
    pub plan: MealPlan,
    pub sha: String,
    pub saved_at: String,
    pub kdf: KdfParams,
    pub revision: u64,
}

const MAX_ATTEMPTS: u32 = 4;

pub async fn read_household_file(
    store: &impl DataStore,
    household_id: &str,
) -> Result<Option<(HouseholdFile, String)>, Error> {
    let Some(remote) = store.read(&household_path(household_id)).await? else { return Ok(None) };
    Ok(Some((parse_household_file(&remote.text, household_id)?, remote.sha)))
}

/// Decrypts a file that was read; `Error::Rollback` if it is older than `min_revision`.
pub async fn open_household_file<C: Crypto>(
    crypto: &C,
    household: &Household<C::Key>,
    file: &HouseholdFile,
    sha: &str,
    min_revision: u64,
) -> Result<Synced, Error> {
    let content = decrypt_household(crypto, &household.key, file).await?;
    if content.revision < min_revision {
        return Err(Error::Rollback { found: content.revision, expected: min_revision });
    }
    Ok(Synced {
        plan: content.plan,
        sha: sha.to_owned(),
        saved_at: content.saved_at,
        kdf: file.kdf.clone(),
        revision: content.revision,
    })
}

pub async fn load_household<C: Crypto>(
    store: &impl DataStore,
    crypto: &C,
    household: &Household<C::Key>,
    min_revision: u64,
) -> Result<Option<Synced>, Error> {
    let Some((file, sha)) = read_household_file(store, &household.id).await? else { return Ok(None) };
    open_household_file(crypto, household, &file, &sha, min_revision).await.map(Some)
}

/// Creates the household's file. `Error::Conflict` if it exists already.
pub async fn create_household<C: Crypto>(
    store: &impl DataStore,
    crypto: &C,
    household: &Household<C::Key>,
    kdf: &KdfParams,
    plan: MealPlan,
    now: &str,
) -> Result<Synced, Error> {
    let content = HouseholdContent { plan, saved_at: now.to_owned(), revision: 1 };
    let file = encrypt_household(crypto, &household.key, kdf, &household.id, &content).await?;
    let message = format!("Haushalt {} eingerichtet", household.id);
    let sha = store.write(&household_path(&household.id), &serialize_household_file(&file), None, &message).await?;
    Ok(Synced { plan: content.plan, sha, saved_at: content.saved_at, kdf: kdf.clone(), revision: 1 })
}

pub struct SaveResult {
    pub synced: Synced,
    /// True if changes made elsewhere were merged in.
    pub merged: bool,
}

pub async fn save_household<C: Crypto>(
    store: &impl DataStore,
    crypto: &C,
    household: &Household<C::Key>,
    base: &Synced,
    plan: MealPlan,
    now: &str,
) -> Result<SaveResult, Error> {
    let mut current = base.clone();
    let mut next = plan;
    let mut merged = false;
    let path = household_path(&household.id);
    let message = format!("Haushalt {} aktualisiert", household.id);
    for attempt in 1.. {
        let content = HouseholdContent { plan: next.clone(), saved_at: now.to_owned(), revision: current.revision + 1 };
        let file = encrypt_household(crypto, &household.key, &current.kdf, &household.id, &content).await?;
        match store.write(&path, &serialize_household_file(&file), Some(&current.sha), &message).await {
            Ok(sha) => {
                let synced = Synced {
                    plan: next,
                    sha,
                    saved_at: content.saved_at,
                    kdf: current.kdf,
                    revision: content.revision,
                };
                return Ok(SaveResult { synced, merged });
            }
            Err(Error::Conflict) if attempt < MAX_ATTEMPTS => {
                // An old version written back must not be merged into the plan.
                let latest =
                    load_household(store, crypto, household, current.revision).await?.ok_or(Error::MissingHousehold)?;
                next = merge_plans(&current.plan, &next, &latest.plan);
                current = latest;
                merged = true;
            }
            Err(error) => return Err(error),
        }
    }
    unreachable!("the loop returns")
}

/// An older version of the plan, from the repository's history.
pub async fn load_version<C: Crypto>(
    store: &impl DataStore,
    crypto: &C,
    household: &Household<C::Key>,
    commit_sha: &str,
) -> Result<Option<HouseholdContent>, Error> {
    let Some(text) = store.read_at(&household_path(&household.id), commit_sha).await? else { return Ok(None) };
    let file = parse_household_file(&text, &household.id)?;
    decrypt_household(crypto, &household.key, &file).await.map(Some)
}

// Repair: bring back the newest genuine version after the file was deleted, damaged or reset.

/// How many versions of the history are looked at when repairing.
const MAX_REPAIR_VERSIONS: usize = 200;
/// Every distinct set of key parameters costs a slow key derivation; a forged history must not make that endless.
const MAX_KEY_DERIVATIONS: usize = 3;

#[derive(Clone, Debug)]
pub struct Restorable<K> {
    /// The file exactly as it was stored: written back unchanged.
    pub text: String,
    pub household: Household<K>,
    pub kdf: KdfParams,
    pub revision: u64,
    pub saved_at: String,
}

/// Searches the history for the version with the highest revision that opens
/// with the household's key. Old versions written back by someone else have a
/// lower revision, files they made up do not open at all. `key_for` gives the
/// key for a file's parameters: the device's stored key, or one derived from
/// the passphrase; None if it has none for them.
pub async fn find_restorable<C: Crypto, F, Fut>(
    store: &impl DataStore,
    crypto: &C,
    household_id: &str,
    key_for: F,
) -> Result<Option<Restorable<C::Key>>, Error>
where
    F: Fn(KdfParams) -> Fut,
    Fut: Future<Output = Result<Option<C::Key>, Error>>,
{
    let path = household_path(household_id);
    let mut keys: Vec<(String, Option<C::Key>)> = Vec::new();
    let mut best: Option<Restorable<C::Key>> = None;
    let mut seen = 0;
    let mut page = 1;
    'pages: while seen < MAX_REPAIR_VERSIONS {
        let commits = store.history(&path, page).await?;
        if commits.is_empty() {
            break;
        }
        page += 1;
        for commit in commits {
            seen += 1;
            if seen > MAX_REPAIR_VERSIONS {
                break 'pages;
            }
            let Some(text) = store.read_at(&path, &commit.sha).await? else { continue };
            let Ok(file) = parse_household_file(&text, household_id) else { continue };
            let kdf_id = format!("{}:{}", file.kdf.iterations, file.kdf.salt);
            let key = match keys.iter().find(|(id, _)| *id == kdf_id) {
                Some((_, key)) => key.clone(),
                None if keys.len() >= MAX_KEY_DERIVATIONS => continue,
                None => {
                    let key = key_for(file.kdf.clone()).await?;
                    keys.push((kdf_id, key.clone()));
                    key
                }
            };
            let Some(key) = key else { continue };
            match decrypt_household(crypto, &key, &file).await {
                Ok(content) => {
                    if best.as_ref().is_none_or(|b| content.revision > b.revision) {
                        best = Some(Restorable {
                            text,
                            household: Household { id: household_id.to_owned(), key },
                            kdf: file.kdf,
                            revision: content.revision,
                            saved_at: content.saved_at,
                        });
                    }
                }
                // Not a genuine version of this household: keep looking.
                Err(Error::Decryption | Error::InvalidHouseholdFile(_)) => {}
                Err(error) => return Err(error),
            }
        }
    }
    Ok(best)
}

/// Writes a version found by [`find_restorable`] back as the current file.
pub async fn restore_household<C: Crypto>(
    store: &impl DataStore,
    crypto: &C,
    restorable: &Restorable<C::Key>,
    current_sha: Option<&str>,
) -> Result<Synced, Error> {
    let id = &restorable.household.id;
    let message = format!("Haushalt {id} wiederhergestellt");
    let sha = store.write(&household_path(id), &restorable.text, current_sha, &message).await?;
    let file = parse_household_file(&restorable.text, id)?;
    open_household_file(crypto, &restorable.household, &file, &sha, 0).await
}
