//! Photos of recipes, for Kochen and Backen. They are kept apart from the document, so it stays
//! small and quick to save: a photo is written once under a new id and never
//! changed; a recipe only refers to it by id. Replacing a photo means a new id.

use serde_json::{Map, Value, json};
use sha2::{Digest, Sha256};
use spaces_core::crypto::{Crypto, decrypt_text, encrypt_text};
use spaces_core::encoding::hex;
use spaces_core::lang::tr;
use spaces_core::{DataStore, Error, is_hex_id};

/// How many photos the ingredients and the preparation of a recipe may have each.
pub const MAX_PAGE_PHOTOS: usize = 10;

/// Photos as data URLs, keyed by photo id.
pub type Photos = Map<String, Value>;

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
    Error::InvalidContent(
        tr("Das Foto ist beschädigt oder kein Bild.", "The photo is damaged or not a picture.").into(),
    )
}

const FORMAT_VERSION: u32 = 1;

/// What differs between the photo files of the apps. The names are in files that exist: never change them.
#[derive(Clone, Copy, Debug)]
pub struct PhotoFormat {
    /// `format` of the encrypted photos of a space.
    pub name: &'static str,
    /// `format` of the photos of published recipes.
    pub public_name: &'static str,
    /// The field with the id of the space, e.g. `householdId`.
    pub space_field: &'static str,
    /// What a space is called in the history of the data repository.
    pub space_label: &'static str,
}

pub fn photo_path(space_id: &str, photo_id: &str) -> String {
    format!("photos/{space_id}/{photo_id}.json")
}

/// Where the public photo is in the data repository.
pub fn public_photo_path(photo_id: &str) -> String {
    format!("public/photos/{photo_id}.json")
}

/// The id of a public photo is derived from its content, so a changed file is noticed.
pub fn content_photo_id(data_url: &str) -> String {
    hex(&Sha256::digest(data_url.as_bytes())[..8])
}

impl PhotoFormat {
    // Encrypted: one file per photo of the space.

    /// Bound to space and photo: a photo file copied elsewhere or swapped with another does not open.
    fn context(&self, space_id: &str, photo_id: &str) -> String {
        format!("{}:v{FORMAT_VERSION}:{space_id}:{photo_id}", self.name)
    }

    pub async fn encrypt<C: Crypto>(
        &self,
        crypto: &C,
        key: &C::Key,
        space_id: &str,
        photo_id: &str,
        data_url: &str,
    ) -> Result<String, Error> {
        if !is_hex_id(photo_id) || !is_photo_data_url(data_url) {
            return Err(invalid_photo());
        }
        let encrypted = encrypt_text(crypto, key, data_url, &self.context(space_id, photo_id)).await?;
        let file = json!({
            "format": self.name, "formatVersion": FORMAT_VERSION, (self.space_field): space_id, "photoId": photo_id,
            "cipher": { "name": "AES-GCM", "iv": encrypted.iv }, "data": encrypted.data,
        });
        Ok(format!("{file}\n"))
    }

    /// `Error::Decryption` for a wrong key or altered file, `Error::InvalidContent` for anything else that is wrong.
    pub async fn decrypt<C: Crypto>(
        &self,
        crypto: &C,
        key: &C::Key,
        space_id: &str,
        photo_id: &str,
        text: &str,
    ) -> Result<String, Error> {
        let raw: Value = serde_json::from_str(text).map_err(|_| invalid_photo())?;
        let field = |k: &str| raw.get(k).and_then(Value::as_str);
        let iv = raw.get("cipher").and_then(|c| c.get("iv")).and_then(Value::as_str);
        let fits = field("format") == Some(self.name)
            && raw.get("formatVersion").and_then(Value::as_f64) == Some(f64::from(FORMAT_VERSION))
            && field(self.space_field) == Some(space_id)
            && field("photoId") == Some(photo_id);
        let (Some(iv), Some(data), true) = (iv, field("data"), fits) else { return Err(invalid_photo()) };
        let data_url = decrypt_text(crypto, key, iv, data, &self.context(space_id, photo_id)).await?;
        if is_photo_data_url(&data_url) { Ok(data_url) } else { Err(invalid_photo()) }
    }

    /// Writes a new photo and returns its id. Photos are never overwritten, so there is no version to pass.
    pub async fn write<C: Crypto>(
        &self,
        store: &impl DataStore,
        crypto: &C,
        key: &C::Key,
        space_id: &str,
        data_url: &str,
    ) -> Result<String, Error> {
        let photo_id = crypto.random_hex(8);
        let text = self.encrypt(crypto, key, space_id, &photo_id, data_url).await?;
        let message = format!("Foto für {} {space_id}", self.space_label);
        store.write(&photo_path(space_id, &photo_id), &text, None, &message).await?;
        Ok(photo_id)
    }

    /// None if the photo is not in the repository (any more).
    pub async fn read<C: Crypto>(
        &self,
        store: &impl DataStore,
        crypto: &C,
        key: &C::Key,
        space_id: &str,
        photo_id: &str,
    ) -> Result<Option<String>, Error> {
        if !is_hex_id(photo_id) {
            return Err(invalid_photo());
        }
        let Some(remote) = store.read(&photo_path(space_id, photo_id)).await? else { return Ok(None) };
        self.decrypt(crypto, key, space_id, photo_id, &remote.text).await.map(Some)
    }

    // Published: in plain text.

    fn parse_public(&self, text: &str, photo_id: &str) -> Option<String> {
        let raw: Value = serde_json::from_str(text).ok()?;
        let data_url = raw.get("dataUrl")?.as_str()?;
        let fits = raw.get("format").and_then(Value::as_str) == Some(self.public_name)
            && raw.get("formatVersion").and_then(Value::as_f64) == Some(1.0)
            && raw.get("photoId").and_then(Value::as_str) == Some(photo_id)
            && is_hex_id(photo_id)
            && is_photo_data_url(data_url)
            && content_photo_id(data_url) == photo_id;
        fits.then(|| data_url.to_owned())
    }

    pub async fn write_public(&self, store: &impl DataStore, data_url: &str) -> Result<String, Error> {
        if !is_photo_data_url(data_url) {
            return Err(invalid_photo());
        }
        let photo_id = content_photo_id(data_url);
        let path = public_photo_path(&photo_id);
        let current = store.read(&path).await?;
        if current.as_ref().is_some_and(|c| self.parse_public(&c.text, &photo_id).is_some()) {
            return Ok(photo_id);
        }
        let text = format!(
            "{}\n",
            json!({ "format": self.public_name, "formatVersion": 1, "photoId": photo_id, "dataUrl": data_url })
        );
        let message = format!("Foto {photo_id} veröffentlicht");
        match store.write(&path, &text, current.as_ref().map(|c| c.sha.as_str()), &message).await {
            // Someone published the same photo at the same time.
            Ok(_) | Err(Error::Conflict) => Ok(photo_id),
            Err(error) => Err(error),
        }
    }

    /// The public photo; None if there is none. `Error::InvalidContent` if the file does not match its id.
    pub async fn read_public(&self, store: &impl DataStore, photo_id: &str) -> Result<Option<String>, Error> {
        if !is_hex_id(photo_id) {
            return Ok(None);
        }
        let Some(remote) = store.read(&public_photo_path(photo_id)).await? else { return Ok(None) };
        self.parse_public(&remote.text, photo_id).map(Some).ok_or_else(invalid_photo)
    }
}
