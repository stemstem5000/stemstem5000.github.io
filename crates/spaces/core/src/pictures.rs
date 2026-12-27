//! Profile pictures. A picture is one small file at the root of the data
//! repository, `pictures/<id>.json`, encrypted with a key of its own. Id and
//! key ([`Picture`]) are in the person's account and, with their name, in the
//! encrypted list of members of each space they are in: so only people who
//! share a space with them can open it, and saving a space does not write the
//! picture again.
//!
//! Another picture replaces the content of the same file, so the lists of
//! members stay right. Someone taken out of a space keeps the key they had.

use crate::lang::tr;
use serde::{Deserialize, Serialize};

use crate::Error;
use crate::crypto::{Crypto, decrypt_text, encrypt_text};
use crate::encoding::{base64_to_bytes, bytes_to_base64, is_base64};
use crate::store::DataStore;
use crate::validation::is_hex_id;

pub const PICTURES_DIR: &str = "pictures";
const FORMAT: &str = "spaces-picture";
const FORMAT_VERSION: u32 = 1;
const DATA_URL_START: &str = "data:image/jpeg;base64,";
/// Longest picture, as a data URL.
pub const MAX_PICTURE_LENGTH: usize = 30_000;

/// Where someone's picture is and how to open it.
#[derive(Clone, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct Picture {
    pub id: String,
    /// 32 bytes, base64.
    pub key: String,
}

impl Picture {
    pub fn new(crypto: &impl Crypto) -> Self {
        Picture { id: crypto.random_hex(8), key: bytes_to_base64(&crypto.random_bytes(32)) }
    }

    /// The id becomes part of a path.
    pub fn is_valid(&self) -> bool {
        is_hex_id(&self.id) && base64_to_bytes(&self.key).is_some_and(|k| k.len() == 32)
    }

    fn path(&self) -> String {
        format!("{PICTURES_DIR}/{}.json", self.id)
    }

    fn context(&self) -> String {
        format!("{FORMAT}:v{FORMAT_VERSION}:{}", self.id)
    }

    async fn key<C: Crypto>(&self, crypto: &C) -> Result<C::Key, Error> {
        crypto.import_key(&base64_to_bytes(&self.key).ok_or(Error::Decryption)?).await
    }
}

#[derive(Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct PictureFile {
    format: String,
    format_version: u32,
    iv: String,
    data: String,
}

/// Only a small JPEG as data URL: it comes from other people and becomes the address of an image.
pub fn is_picture(data_url: &str) -> bool {
    data_url.len() <= MAX_PICTURE_LENGTH
        && data_url.strip_prefix(DATA_URL_START).is_some_and(|data| !data.is_empty() && is_base64(data))
}

/// Writes the picture, in place of the one that was there.
pub async fn write_picture<C: Crypto>(
    store: &impl DataStore,
    crypto: &C,
    picture: &Picture,
    data_url: &str,
) -> Result<(), Error> {
    if !is_picture(data_url) {
        return Err(Error::Other(tr("Dieses Bild geht nicht.", "This picture does not work.").into()));
    }
    let encrypted = encrypt_text(crypto, &picture.key(crypto).await?, data_url, &picture.context()).await?;
    let file =
        PictureFile { format: FORMAT.into(), format_version: FORMAT_VERSION, iv: encrypted.iv, data: encrypted.data };
    let text = format!("{}\n", serde_json::to_string_pretty(&file).expect("files serialize"));
    let before = store.read(&picture.path()).await?;
    store.write(&picture.path(), &text, before.as_ref().map(|f| f.sha.as_str()), "Profilbild gespeichert").await?;
    Ok(())
}

/// The picture as data URL; None if there is none (any more).
pub async fn read_picture<C: Crypto>(
    store: &impl DataStore,
    crypto: &C,
    picture: &Picture,
) -> Result<Option<String>, Error> {
    let Some(remote) = store.read(&picture.path()).await? else { return Ok(None) };
    let file: PictureFile = serde_json::from_str(&remote.text).map_err(|_| Error::Decryption)?;
    if file.format != FORMAT || file.format_version != FORMAT_VERSION {
        return Err(Error::Decryption);
    }
    let text = decrypt_text(crypto, &picture.key(crypto).await?, &file.iv, &file.data, &picture.context()).await?;
    Ok(Some(text).filter(|t| is_picture(t)))
}

pub async fn remove_picture(store: &impl DataStore, picture: &Picture) -> Result<(), Error> {
    let Some(file) = store.read(&picture.path()).await? else { return Ok(()) };
    store.remove(&picture.path(), &file.sha, "Profilbild entfernt").await
}
