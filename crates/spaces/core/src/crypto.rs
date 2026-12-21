//! End-to-end encryption of a space, and signatures.
//!
//! The key is derived from the space's passphrase (PBKDF2-SHA-256, AES-GCM
//! 256 bit) and never leaves the device; GitHub only ever stores ciphertext.
//! AES-GCM also detects any change to the ciphertext. Signatures are ECDSA
//! P-256 with SHA-256, written as `r‖s` (64 bytes), as WebCrypto does.

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::Error;
use crate::encoding::{base64_to_bytes, bytes_to_base64};

pub const DEFAULT_ITERATIONS: u32 = 600_000;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct KdfParams {
    /// Always `PBKDF2`.
    pub name: String,
    /// Always `SHA-256`.
    pub hash: String,
    pub iterations: u32,
    /// base64, 16 random bytes
    pub salt: String,
    /// The key is random, not derived from a passphrase: the salt only names
    /// the key (a new key gets a new salt), and no passphrase opens it.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub random: bool,
}

/// The public half of an ECDSA P-256 key as JSON Web Key.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct PublicJwk {
    pub kty: String,
    pub crv: String,
    pub x: String,
    pub y: String,
}

impl PublicJwk {
    /// A stable text form, to compare and remember keys.
    pub fn key_id(&self) -> String {
        format!("{}.{}", self.x, self.y)
    }

    /// The public part of a private key in JWK form.
    pub fn from_private(jwk: &Value) -> Option<Self> {
        let field = |k: &str| jwk.get(k).and_then(Value::as_str).map(str::to_owned);
        let key = Self { kty: field("kty")?, crv: field("crv")?, x: field("x")?, y: field("y")? };
        key.is_valid().then_some(key)
    }

    /// EC, P-256 and two coordinates of 32 bytes (43 base64url characters).
    pub fn is_valid(&self) -> bool {
        let coordinate =
            |c: &str| c.len() == 43 && c.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_');
        self.kty == "EC" && self.crv == "P-256" && coordinate(&self.x) && coordinate(&self.y)
    }
}

/// The cryptography the shared mode needs. In the browser this is WebCrypto.
#[allow(async_fn_in_trait)]
pub trait Crypto {
    /// An AES-GCM key derived from a passphrase.
    type Key: Clone;
    type SignKey: Clone;
    type VerifyKey: Clone;

    fn random_bytes(&self, length: usize) -> Vec<u8>;
    async fn derive_key(&self, passphrase: &str, kdf: &KdfParams) -> Result<Self::Key, Error>;
    /// The 32 bytes of the key [`Crypto::derive_key`] gives, to keep in an
    /// account's keyring (encrypted with the account's key).
    async fn derive_bits(&self, passphrase: &str, kdf: &KdfParams) -> Result<Vec<u8>, Error>;
    /// The AES-GCM key of 32 raw bytes, as [`Crypto::derive_bits`] gives them.
    async fn import_key(&self, raw: &[u8]) -> Result<Self::Key, Error>;
    async fn sha256(&self, data: &[u8]) -> Result<Vec<u8>, Error>;
    async fn encrypt(&self, key: &Self::Key, iv: &[u8], context: &[u8], plain: &[u8]) -> Result<Vec<u8>, Error>;
    /// `Error::Decryption` for a wrong key or altered data.
    async fn decrypt(&self, key: &Self::Key, iv: &[u8], context: &[u8], data: &[u8]) -> Result<Vec<u8>, Error>;
    /// A new key pair: the private key as JWK (with `d`) and its public half.
    async fn generate_signing_key(&self) -> Result<(Value, PublicJwk), Error>;
    async fn import_sign_key(&self, private_jwk: &Value) -> Result<Self::SignKey, Error>;
    async fn import_verify_key(&self, public_jwk: &PublicJwk) -> Result<Self::VerifyKey, Error>;
    async fn sign(&self, key: &Self::SignKey, data: &[u8]) -> Result<Vec<u8>, Error>;
    async fn verify(&self, key: &Self::VerifyKey, signature: &[u8], data: &[u8]) -> bool;
    /// A new ECDH P-256 key pair, to encrypt for its owner: private JWK and public half.
    async fn generate_agreement_key(&self) -> Result<(Value, PublicJwk), Error>;
    /// The 32 bytes both owners reach with their own private and the other's public key (ECDH).
    async fn agree(&self, private_jwk: &Value, public_jwk: &PublicJwk) -> Result<Vec<u8>, Error>;

    fn random_hex(&self, bytes: usize) -> String {
        crate::encoding::hex(&self.random_bytes(bytes))
    }
}

pub fn new_kdf_params(crypto: &impl Crypto, iterations: u32) -> KdfParams {
    KdfParams {
        name: "PBKDF2".into(),
        hash: "SHA-256".into(),
        iterations,
        salt: bytes_to_base64(&crypto.random_bytes(16)),
        random: false,
    }
}

/// The parameters written for a random key (see [`KdfParams::random`]).
pub fn random_key_params(crypto: &impl Crypto) -> KdfParams {
    KdfParams { random: true, ..new_kdf_params(crypto, 1000) }
}

/// A new random AES-GCM key: its 32 raw bytes and the key, ready to use.
pub async fn new_random_key<C: Crypto>(crypto: &C) -> Result<(Vec<u8>, C::Key), Error> {
    let raw = crypto.random_bytes(32);
    let key = crypto.import_key(&raw).await?;
    Ok((raw, key))
}

/// Ciphertext and its random IV, both base64.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Encrypted {
    pub iv: String,
    pub data: String,
}

/// `context` is bound to the ciphertext: decrypting it in another context fails.
pub async fn encrypt_text<C: Crypto>(crypto: &C, key: &C::Key, text: &str, context: &str) -> Result<Encrypted, Error> {
    let iv = crypto.random_bytes(12);
    let data = crypto.encrypt(key, &iv, context.as_bytes(), text.as_bytes()).await?;
    Ok(Encrypted { iv: bytes_to_base64(&iv), data: bytes_to_base64(&data) })
}

pub async fn decrypt_text<C: Crypto>(
    crypto: &C,
    key: &C::Key,
    iv: &str,
    data: &str,
    context: &str,
) -> Result<String, Error> {
    let iv = base64_to_bytes(iv).ok_or(Error::Decryption)?;
    let data = base64_to_bytes(data).ok_or(Error::Decryption)?;
    let plain = crypto.decrypt(key, &iv, context.as_bytes(), &data).await?;
    String::from_utf8(plain).map_err(|_| Error::Decryption)
}
