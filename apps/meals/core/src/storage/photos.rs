//! Photos of dishes. They are kept apart from the plan, so the plan stays
//! small and quick to save: a photo is written once under a new id and never
//! changed; a meal only refers to it by id. Replacing a photo means a new id.

use serde_json::{Value, json};

use super::Error;
use super::crypto::{Crypto, decrypt_text, encrypt_text};
use super::store::DataStore;
use crate::validation::is_hex_id;

/// A JPEG, PNG or WebP image as data URL, the form the browser shows.
pub fn is_photo_data_url(value: &str) -> bool {
    let Some(rest) = value.strip_prefix("data:image/") else { return false };
    let Some((kind, data)) = rest.split_once(";base64,") else { return false };
    let body = data.trim_end_matches('=');
    matches!(kind, "jpeg" | "png" | "webp")
        && !body.is_empty()
        && data.len() - body.len() <= 2
        && body.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'+' || b == b'/')
}

fn invalid_photo() -> Error {
    Error::InvalidContent("Das Foto ist beschädigt oder kein Bild.".into())
}

// Shared mode: one encrypted file per photo in the data repository.

const PHOTO_FORMAT: &str = "meal-plan-photo";
const PHOTO_FORMAT_VERSION: u32 = 1;

pub fn photo_path(household_id: &str, photo_id: &str) -> String {
    format!("photos/{household_id}/{photo_id}.json")
}

/// Bound to household and photo: a photo file copied elsewhere or swapped with another does not open.
fn context(household_id: &str, photo_id: &str) -> String {
    format!("{PHOTO_FORMAT}:v{PHOTO_FORMAT_VERSION}:{household_id}:{photo_id}")
}

pub async fn encrypt_photo<C: Crypto>(
    crypto: &C,
    key: &C::Key,
    household_id: &str,
    photo_id: &str,
    data_url: &str,
) -> Result<String, Error> {
    if !is_hex_id(photo_id) || !is_photo_data_url(data_url) {
        return Err(invalid_photo());
    }
    let encrypted = encrypt_text(crypto, key, data_url, &context(household_id, photo_id)).await?;
    let file = json!({
        "format": PHOTO_FORMAT, "formatVersion": PHOTO_FORMAT_VERSION, "householdId": household_id, "photoId": photo_id,
        "cipher": { "name": "AES-GCM", "iv": encrypted.iv }, "data": encrypted.data,
    });
    Ok(format!("{file}\n"))
}

/// `Error::Decryption` for a wrong key or altered file, `Error::InvalidContent` for anything else that is wrong.
pub async fn decrypt_photo<C: Crypto>(
    crypto: &C,
    key: &C::Key,
    household_id: &str,
    photo_id: &str,
    text: &str,
) -> Result<String, Error> {
    let raw: Value = serde_json::from_str(text).map_err(|_| invalid_photo())?;
    let field = |k: &str| raw.get(k).and_then(Value::as_str);
    let iv = raw.get("cipher").and_then(|c| c.get("iv")).and_then(Value::as_str);
    let fits = field("format") == Some(PHOTO_FORMAT)
        && raw.get("formatVersion").and_then(Value::as_f64) == Some(f64::from(PHOTO_FORMAT_VERSION))
        && field("householdId") == Some(household_id)
        && field("photoId") == Some(photo_id);
    let (Some(iv), Some(data), true) = (iv, field("data"), fits) else { return Err(invalid_photo()) };
    let data_url = decrypt_text(crypto, key, iv, data, &context(household_id, photo_id)).await?;
    if is_photo_data_url(&data_url) { Ok(data_url) } else { Err(invalid_photo()) }
}

/// Writes a new photo and returns its id. Photos are never overwritten, so there is no version to pass.
pub async fn write_shared_photo<C: Crypto>(
    store: &impl DataStore,
    crypto: &C,
    key: &C::Key,
    household_id: &str,
    data_url: &str,
) -> Result<String, Error> {
    let photo_id = crypto.random_hex(8);
    let text = encrypt_photo(crypto, key, household_id, &photo_id, data_url).await?;
    let message = format!("Foto für Haushalt {household_id}");
    store.write(&photo_path(household_id, &photo_id), &text, None, &message).await?;
    Ok(photo_id)
}

/// None if the photo is not in the repository (any more).
pub async fn read_shared_photo<C: Crypto>(
    store: &impl DataStore,
    crypto: &C,
    key: &C::Key,
    household_id: &str,
    photo_id: &str,
) -> Result<Option<String>, Error> {
    if !is_hex_id(photo_id) {
        return Err(invalid_photo());
    }
    let Some(remote) = store.read(&photo_path(household_id, photo_id)).await? else { return Ok(None) };
    decrypt_photo(crypto, key, household_id, photo_id, &remote.text).await.map(Some)
}
