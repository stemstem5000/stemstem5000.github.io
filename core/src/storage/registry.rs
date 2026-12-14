//! The list of households, signed by the admin (ECDSA P-256). The public key
//! is part of the app's code, the private key stays with the admin. Anyone
//! with access to the data repository can change the file, but without the
//! private key the signature breaks and the app refuses it: only the admin
//! can add households.

use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use super::Error;
use super::crypto::{Crypto, PublicJwk};
use super::encoding::{base64_to_bytes, bytes_to_base64};
use super::store::DataStore;
use crate::dates::is_iso_datetime;
use crate::validation::{is_hex_id, js_length};

pub const REGISTRY_PATH: &str = "registry.json";
pub const REGISTRY_FORMAT: &str = "meal-plan-registry";

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RegistryEntry {
    pub id: String,
    /// A label for the admin, visible to everyone with repository access; the plan's contents stay encrypted.
    pub label: String,
    pub created_at: String,
}

/// Exactly the bytes that are signed: fixed key order, so signing and checking always agree.
fn canonical(households: &[RegistryEntry]) -> Vec<u8> {
    json!({ "format": REGISTRY_FORMAT, "formatVersion": 1, "households": households }).to_string().into_bytes()
}

pub async fn sign_registry<C: Crypto>(
    crypto: &C,
    key: &C::SignKey,
    households: &[RegistryEntry],
) -> Result<String, Error> {
    let signature = crypto.sign(key, &canonical(households)).await?;
    let registry = json!({
        "format": REGISTRY_FORMAT, "formatVersion": 1, "households": households, "signature": bytes_to_base64(&signature),
    });
    Ok(format!("{}\n", serde_json::to_string_pretty(&registry).expect("values serialize")))
}

fn invalid(message: &str) -> Error {
    Error::InvalidRegistry(message.into())
}

/// Parses the file and checks the signature; `Error::InvalidRegistry` if anything is off.
pub async fn verify_registry<C: Crypto>(
    crypto: &C,
    key: &C::VerifyKey,
    text: &str,
) -> Result<Vec<RegistryEntry>, Error> {
    let raw: Value =
        serde_json::from_str(text).map_err(|_| invalid("Das Haushaltsverzeichnis ist kein gültiges JSON."))?;
    let format_error = || invalid("Das Haushaltsverzeichnis hat ein ungültiges Format.");
    let households: Vec<RegistryEntry> =
        serde_json::from_value(raw.get("households").cloned().ok_or_else(format_error)?).map_err(|_| format_error())?;
    let signature = raw.get("signature").and_then(Value::as_str).filter(|s| !s.is_empty());
    let valid = raw.get("format").and_then(Value::as_str) == Some(REGISTRY_FORMAT)
        && raw.get("formatVersion").and_then(Value::as_f64) == Some(1.0)
        && households.iter().all(|h| {
            is_hex_id(&h.id)
                && !h.label.trim().is_empty()
                && js_length(h.label.trim()) <= 100
                && is_iso_datetime(&h.created_at)
        });
    let (Some(signature), true) = (signature, valid) else { return Err(format_error()) };
    // zod trims the labels before the signature is checked.
    let households: Vec<RegistryEntry> =
        households.into_iter().map(|h| RegistryEntry { label: h.label.trim().to_owned(), ..h }).collect();
    let signature = base64_to_bytes(signature).unwrap_or_default();
    if !crypto.verify(key, &signature, &canonical(&households)).await {
        return Err(invalid(
            "Die Signatur des Haushaltsverzeichnisses stimmt nicht – es wurde ohne Admin-Schlüssel verändert.",
        ));
    }
    Ok(households)
}

/// True if the private key belongs to the public key built into the app.
pub async fn keys_match<C: Crypto>(crypto: &C, private: &C::SignKey, public: &PublicJwk) -> bool {
    let Ok(verify_key) = crypto.import_verify_key(public).await else { return false };
    let Ok(probe) = sign_registry(crypto, private, &[]).await else { return false };
    verify_registry(crypto, &verify_key, &probe).await.is_ok()
}

#[derive(Clone, Debug, PartialEq)]
pub struct LoadedRegistry {
    pub households: Vec<RegistryEntry>,
    /// sha of the newest registry.json, needed to write the next version.
    pub sha: String,
    /// True if the newest version was not signed by the admin and an older, valid one is used instead.
    pub tampered: bool,
    /// The validly signed file that was used, for the device to keep as a fallback.
    pub text: String,
}

/// How many old versions are checked for a valid signature before giving up.
const MAX_REGISTRY_VERSIONS: usize = 500;

/// Loads the newest correctly signed registry. If someone with repository
/// access replaced it, the newest valid version from the history is used, so
/// a forged registry neither adds households nor locks everyone out. If even
/// that is buried under too many forged versions, `cached` (the last valid
/// registry this device saw) is used. None if there is no registry yet.
pub async fn load_registry<C: Crypto>(
    store: &impl DataStore,
    crypto: &C,
    key: &C::VerifyKey,
    cached: Option<&str>,
) -> Result<Option<LoadedRegistry>, Error> {
    let Some(latest) = store.read(REGISTRY_PATH).await? else { return Ok(None) };
    let valid = async |text: &str| match verify_registry(crypto, key, text).await {
        Ok(households) => Ok(Some(households)),
        Err(Error::InvalidRegistry(_)) => Ok(None),
        Err(error) => Err(error),
    };

    if let Some(households) = valid(&latest.text).await? {
        return Ok(Some(LoadedRegistry { households, sha: latest.sha, tampered: false, text: latest.text }));
    }

    let mut checked = 0;
    let mut page = 1;
    'pages: while checked < MAX_REGISTRY_VERSIONS {
        let commits = store.history(REGISTRY_PATH, page).await?;
        if commits.is_empty() {
            break;
        }
        page += 1;
        for commit in commits {
            checked += 1;
            if checked > MAX_REGISTRY_VERSIONS {
                break 'pages;
            }
            let Some(text) = store.read_at(REGISTRY_PATH, &commit.sha).await? else { continue };
            if let Some(households) = valid(&text).await? {
                return Ok(Some(LoadedRegistry { households, sha: latest.sha, tampered: true, text }));
            }
        }
    }

    if let Some(cached) = cached
        && let Some(households) = valid(cached).await?
    {
        return Ok(Some(LoadedRegistry { households, sha: latest.sha, tampered: true, text: cached.to_owned() }));
    }
    Err(invalid(
        "Das Haushaltsverzeichnis wurde ohne Admin-Schlüssel verändert, und es gibt keine gültige frühere Version.",
    ))
}
