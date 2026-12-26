//! Pure-Rust implementations for tests (feature `test-support`).

use std::cell::Cell;

use crate::Error;
use crate::crypto::{Crypto, KdfParams, PublicJwk};
use crate::encoding::{base64_to_bytes, base64_url_to_bytes, bytes_to_base64_url};
use aes_gcm::aead::{Aead, KeyInit, Payload};
use aes_gcm::{Aes256Gcm, Nonce};
use p256::ecdsa::signature::{Signer, Verifier};
use p256::ecdsa::{Signature, SigningKey, VerifyingKey};
use serde_json::{Value, json};
use sha2::Sha256;

/// The same algorithms as WebCrypto, in pure Rust, so the storage logic can be tested without a browser.
pub struct TestCrypto {
    state: Cell<u64>,
}

impl Default for TestCrypto {
    fn default() -> Self {
        Self { state: Cell::new(0x2545_f491_4f6c_dd1d) }
    }
}

impl TestCrypto {
    pub fn new() -> Self {
        Self::default()
    }
}

impl Crypto for TestCrypto {
    type Key = [u8; 32];
    type SignKey = SigningKey;
    type VerifyKey = VerifyingKey;

    fn random_bytes(&self, length: usize) -> Vec<u8> {
        (0..length)
            .map(|_| {
                // xorshift64*
                let mut x = self.state.get();
                x ^= x >> 12;
                x ^= x << 25;
                x ^= x >> 27;
                self.state.set(x);
                (x.wrapping_mul(0x2545_f491_4f6c_dd1d) >> 56) as u8
            })
            .collect()
    }

    async fn derive_key(&self, passphrase: &str, kdf: &KdfParams) -> Result<[u8; 32], Error> {
        let salt = base64_to_bytes(&kdf.salt).ok_or(Error::Decryption)?;
        let mut key = [0u8; 32];
        pbkdf2::pbkdf2_hmac::<Sha256>(passphrase.as_bytes(), &salt, kdf.iterations, &mut key);
        Ok(key)
    }

    async fn derive_bits(&self, passphrase: &str, kdf: &KdfParams) -> Result<Vec<u8>, Error> {
        Ok(self.derive_key(passphrase, kdf).await?.to_vec())
    }

    async fn import_key(&self, raw: &[u8]) -> Result<[u8; 32], Error> {
        raw.try_into().map_err(|_| Error::Decryption)
    }

    async fn sha256(&self, data: &[u8]) -> Result<Vec<u8>, Error> {
        use sha2::Digest;
        Ok(Sha256::digest(data).to_vec())
    }

    async fn encrypt(&self, key: &[u8; 32], iv: &[u8], context: &[u8], plain: &[u8]) -> Result<Vec<u8>, Error> {
        let nonce: [u8; 12] = iv.try_into().map_err(|_| Error::Decryption)?;
        let cipher = Aes256Gcm::new_from_slice(key).expect("32 bytes");
        cipher.encrypt(&Nonce::from(nonce), Payload { msg: plain, aad: context }).map_err(|_| Error::Decryption)
    }

    async fn decrypt(&self, key: &[u8; 32], iv: &[u8], context: &[u8], data: &[u8]) -> Result<Vec<u8>, Error> {
        let nonce: [u8; 12] = iv.try_into().map_err(|_| Error::Decryption)?;
        let cipher = Aes256Gcm::new_from_slice(key).expect("32 bytes");
        cipher.decrypt(&Nonce::from(nonce), Payload { msg: data, aad: context }).map_err(|_| Error::Decryption)
    }

    async fn generate_signing_key(&self) -> Result<(Value, PublicJwk), Error> {
        let key = loop {
            if let Ok(key) = SigningKey::from_slice(&self.random_bytes(32)) {
                break key;
            }
        };
        // Uncompressed SEC1: 0x04, then x and y with 32 bytes each.
        let point = key.verifying_key().to_sec1_point(false);
        let (x, y) = point.as_bytes()[1..].split_at(32);
        let public =
            PublicJwk { kty: "EC".into(), crv: "P-256".into(), x: bytes_to_base64_url(x), y: bytes_to_base64_url(y) };
        // The order WebCrypto exports a private key in.
        let private = json!({
            "crv": "P-256", "d": bytes_to_base64_url(&key.to_bytes()), "ext": true, "key_ops": ["sign"],
            "kty": "EC", "x": public.x, "y": public.y,
        });
        Ok((private, public))
    }

    async fn import_sign_key(&self, private_jwk: &Value) -> Result<SigningKey, Error> {
        let d = private_jwk.get("d").and_then(Value::as_str).and_then(base64_url_to_bytes);
        d.and_then(|d| SigningKey::from_slice(&d).ok()).ok_or(Error::Other("Ungültiger Schlüssel".into()))
    }

    async fn import_verify_key(&self, public: &PublicJwk) -> Result<VerifyingKey, Error> {
        let bad = || Error::Other("Ungültiger Schlüssel".into());
        let x = base64_url_to_bytes(&public.x).ok_or_else(bad)?;
        let y = base64_url_to_bytes(&public.y).ok_or_else(bad)?;
        if x.len() != 32 || y.len() != 32 {
            return Err(bad());
        }
        let point = [&[0x04][..], &x, &y].concat();
        VerifyingKey::from_sec1_bytes(&point).map_err(|_| bad())
    }

    async fn sign(&self, key: &SigningKey, data: &[u8]) -> Result<Vec<u8>, Error> {
        let signature: Signature = key.sign(data);
        Ok(signature.to_bytes().to_vec())
    }

    async fn verify(&self, key: &VerifyingKey, signature: &[u8], data: &[u8]) -> bool {
        Signature::from_slice(signature).is_ok_and(|s| key.verify(data, &s).is_ok())
    }

    async fn generate_agreement_key(&self) -> Result<(Value, PublicJwk), Error> {
        // On the same curve, with the same parts.
        let (mut private, public) = self.generate_signing_key().await?;
        private["key_ops"] = json!(["deriveBits"]);
        Ok((private, public))
    }

    async fn agree(&self, private_jwk: &Value, public: &PublicJwk) -> Result<Vec<u8>, Error> {
        let private = self.import_sign_key(private_jwk).await?;
        let public = self.import_verify_key(public).await?;
        let shared = p256::ecdh::diffie_hellman(private.as_nonzero_scalar(), public.as_affine());
        Ok(shared.raw_secret_bytes().to_vec())
    }
}

pub fn block_on<F: Future>(future: F) -> F::Output {
    pollster::block_on(future)
}
