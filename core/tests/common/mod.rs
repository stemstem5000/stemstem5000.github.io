#![allow(dead_code)]

use std::cell::Cell;

use aes_gcm::aead::{Aead, KeyInit, Payload};
use aes_gcm::{Aes256Gcm, Nonce};
use mahlzeiten_core::storage::crypto::{Crypto, PublicJwk};
use mahlzeiten_core::storage::encoding::{base64_to_bytes, base64_url_to_bytes, bytes_to_base64_url};
use mahlzeiten_core::storage::{Error, KdfParams};
use mahlzeiten_core::{Effort, Frequency, Meal, MealPlan, create_default_settings};
use p256::EncodedPoint;
use p256::ecdsa::signature::{Signer, Verifier};
use p256::ecdsa::{Signature, SigningKey, VerifyingKey};
use serde_json::{Value, json};
use sha2::Sha256;

/// The same algorithms as WebCrypto, in pure Rust, so the storage logic can be tested without a browser.
pub struct TestCrypto {
    state: Cell<u64>,
}

impl TestCrypto {
    pub fn new() -> Self {
        Self { state: Cell::new(0x2545_f491_4f6c_dd1d) }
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
        let point = key.verifying_key().to_encoded_point(false);
        let public = PublicJwk {
            kty: "EC".into(),
            crv: "P-256".into(),
            x: bytes_to_base64_url(point.x().expect("x")),
            y: bytes_to_base64_url(point.y().expect("y")),
        };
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
        let point = EncodedPoint::from_affine_coordinates(x.as_slice().into(), y.as_slice().into(), false);
        VerifyingKey::from_encoded_point(&point).map_err(|_| bad())
    }

    async fn sign(&self, key: &SigningKey, data: &[u8]) -> Result<Vec<u8>, Error> {
        let signature: Signature = key.sign(data);
        Ok(signature.to_bytes().to_vec())
    }

    async fn verify(&self, key: &VerifyingKey, signature: &[u8], data: &[u8]) -> bool {
        Signature::from_slice(signature).is_ok_and(|s| key.verify(data, &s).is_ok())
    }
}

pub fn block_on<F: Future>(future: F) -> F::Output {
    pollster::block_on(future)
}

pub fn meal(id: &str, name: &str) -> Meal {
    Meal {
        id: id.into(),
        name: name.into(),
        frequency: Frequency::Often,
        effort: Effort::Normal,
        tags: vec![],
        slot_ids: vec![],
        active: true,
        last_cooked: None,
        note: String::new(),
        ingredients: String::new(),
        recipe: String::new(),
        photo_id: None,
        source: None,
        published: None,
    }
}

fn with(mut meal: Meal, change: impl FnOnce(&mut Meal)) -> Meal {
    change(&mut meal);
    meal
}

fn tags(list: &[&str]) -> Vec<String> {
    list.iter().map(|t| (*t).to_owned()).collect()
}

/// A Monday.
pub const MONDAY: &str = "2026-12-14";

/// Fixed, fictional repertoire for deterministic tests (as in the Vitest fixture).
/// Default settings: slot-1 = Mittag, slot-2 = Abend.
pub fn test_plan() -> MealPlan {
    MealPlan {
        meals: vec![
            with(meal("meal-1", "Pasta"), |m| m.tags = tags(&["Pasta"])),
            with(meal("meal-2", "Curry"), |m| {
                m.effort = Effort::Quick;
                m.tags = tags(&["vegetarisch"]);
            }),
            with(meal("meal-3", "Risotto"), |m| m.frequency = Frequency::Regular),
            with(meal("meal-4", "Lasagne"), |m| {
                m.frequency = Frequency::Occasional;
                m.effort = Effort::Elaborate;
                m.tags = tags(&["Pasta"]);
            }),
            with(meal("meal-5", "Fondue"), |m| {
                m.frequency = Frequency::Rare;
                m.effort = Effort::Elaborate;
                m.last_cooked = Some("2026-11-20".into());
            }),
            with(meal("meal-6", "Omelette"), |m| m.effort = Effort::Quick),
            with(meal("meal-7", "Tacos"), |m| {
                m.frequency = Frequency::Regular;
                m.effort = Effort::Quick;
            }),
            with(meal("meal-8", "Salat"), |m| {
                m.effort = Effort::Quick;
                m.slot_ids = vec!["slot-1".into()];
            }),
        ],
        settings: create_default_settings(),
        entries: vec![],
    }
}

/// The test repertoire plus enough quick everyday meals to fill every slot.
pub fn large_plan() -> MealPlan {
    let mut plan = test_plan();
    for i in 0..10 {
        plan.meals
            .push(with(meal(&format!("meal-{}", i + 9), &format!("Alltag {}", i + 1)), |m| m.effort = Effort::Quick));
    }
    plan
}
