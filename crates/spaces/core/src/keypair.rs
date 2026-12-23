//! Key pairs that let others encrypt something for a person (ECDH P-256).
//!
//! A pair is one file in the data repository: the public half readable, the
//! private half encrypted with the person's account key, which stays the same
//! through a new password. Someone with a token could put a key of their own
//! there; the encryption of the private half is bound to the public one, so
//! the owner's device notices and brings the real one back from the history.

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::Error;
use crate::account::Wrapped;
use crate::crypto::{Crypto, PublicJwk, decrypt_text, encrypt_text};
use crate::store::DataStore;

const FORMAT_VERSION: u32 = 1;

/// A key pair, opened.
#[derive(Clone, Debug, PartialEq)]
pub struct KeyPair {
    pub public: PublicJwk,
    pub(crate) private: Value,
}

#[derive(Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct KeyFile {
    format: String,
    format_version: u32,
    public: PublicJwk,
    /// The private key as JWK, encrypted with the account's key.
    private: Wrapped,
}

/// Which file holds the pair and what it is for.
pub(crate) struct KeyPlace<'a> {
    pub path: String,
    pub format: &'a str,
    /// Bound to the private half, with the format and the public one.
    pub owner: &'a str,
    /// For the commit messages, e.g. «Ticket-Schlüssel von anna».
    pub label: String,
}

impl KeyPlace<'_> {
    fn context(&self, public: &PublicJwk) -> String {
        format!("{}:v{FORMAT_VERSION}:{}:{}", self.format, self.owner, public.key_id())
    }

    async fn open<C: Crypto>(&self, crypto: &C, key: &C::Key, text: &str) -> Option<KeyPair> {
        let file = parse(self.format, text)?;
        let context = self.context(&file.public);
        let private = decrypt_text(crypto, key, &file.private.iv, &file.private.data, &context).await.ok()?;
        Some(KeyPair { public: file.public, private: serde_json::from_str(&private).ok()? })
    }
}

fn parse(format: &str, text: &str) -> Option<KeyFile> {
    let file: KeyFile = serde_json::from_str(text).ok()?;
    (file.format == format && file.format_version == FORMAT_VERSION && file.public.is_valid()).then_some(file)
}

/// The public half in a key file; None if it is no such file.
pub(crate) fn public_key(format: &str, text: &str) -> Option<PublicJwk> {
    parse(format, text).map(|f| f.public)
}

/// The pair in `place`; `key` is the key of its owner's account. If the file
/// is gone or was changed, the newest version that `key` opens comes back from
/// the history. Only if there is none, a new pair is made.
pub(crate) async fn open_pair<C: Crypto>(
    store: &impl DataStore,
    crypto: &C,
    place: &KeyPlace<'_>,
    key: &C::Key,
) -> Result<KeyPair, Error> {
    // Again after a conflict: another device of the person was faster.
    for _ in 0..3 {
        let current = store.read(&place.path).await?;
        if let Some(file) = &current
            && let Some(found) = place.open(crypto, key, &file.text).await
        {
            return Ok(found);
        }
        let sha = current.as_ref().map(|f| f.sha.as_str());
        let mut restored = None;
        for commit in store.history(&place.path, 1).await? {
            // At a commit that removed the file there is nothing to read.
            let Some(text) = store.read_at(&place.path, &commit.sha).await? else { continue };
            if let Some(found) = place.open(crypto, key, &text).await {
                restored = Some((found, text));
                break;
            }
        }
        let (pair, text, message) = match restored {
            Some((pair, text)) => (pair, text, format!("{} wiederhergestellt", place.label)),
            None => {
                let (private, public) = crypto.generate_agreement_key().await?;
                let sealed = encrypt_text(crypto, key, &private.to_string(), &place.context(&public)).await?;
                let file = KeyFile {
                    format: place.format.into(),
                    format_version: FORMAT_VERSION,
                    public: public.clone(),
                    private: Wrapped { iv: sealed.iv, data: sealed.data },
                };
                let text = format!("{}\n", serde_json::to_string_pretty(&file).expect("files serialize"));
                (KeyPair { public, private }, text, format!("{} angelegt", place.label))
            }
        };
        match store.write(&place.path, &text, sha, &message).await {
            Ok(_) => return Ok(pair),
            Err(Error::Conflict) => continue,
            Err(error) => return Err(error),
        }
    }
    Err(Error::Conflict)
}

/// The key two people reach, each with their own private and the other's
/// public key; `context` says what it is for.
pub(crate) async fn shared_key<C: Crypto>(
    crypto: &C,
    private: &Value,
    public: &PublicJwk,
    context: &str,
) -> Result<C::Key, Error> {
    let mut input = format!("{context}:").into_bytes();
    input.extend(crypto.agree(private, public).await?);
    crypto.import_key(&crypto.sha256(&input).await?).await
}
