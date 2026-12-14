//! The core's [`Crypto`] with the browser's WebCrypto. Keys are `CryptoKey`s:
//! the household key is not extractable, so once stored on a device it can be
//! used but not read out again.

use js_sys::{Array, Object, Reflect, Uint8Array};
use mahlzeiten_core::storage::Error;
use mahlzeiten_core::storage::crypto::{Crypto, KdfParams, PublicJwk};
use mahlzeiten_core::storage::encoding::base64_to_bytes;
use serde_json::{Value, json};
use wasm_bindgen::{JsCast, JsValue};
use wasm_bindgen_futures::JsFuture;
use web_sys::{CryptoKey, SubtleCrypto};

use crate::browser::{get, js_object, window};

#[derive(Clone, Copy, Default)]
pub struct WebCrypto;

fn crypto() -> web_sys::Crypto {
    window().crypto().expect("WebCrypto")
}

fn subtle() -> SubtleCrypto {
    crypto().subtle()
}

fn usages(list: &[&str]) -> JsValue {
    list.iter().map(|u| JsValue::from_str(u)).collect::<Array>().into()
}

fn with_bytes(object: Object, key: &str, bytes: &[u8]) -> Object {
    Reflect::set(&object, &key.into(), &Uint8Array::from(bytes)).expect("plain object");
    object
}

fn bytes_of(value: JsValue) -> Vec<u8> {
    Uint8Array::new(&value).to_vec()
}

async fn settle(promise: Result<js_sys::Promise, JsValue>) -> Result<JsValue, JsValue> {
    JsFuture::from(promise?).await
}

fn ecdsa() -> Object {
    js_object(&json!({ "name": "ECDSA", "namedCurve": "P-256" }))
}

fn sign_params() -> Object {
    js_object(&json!({ "name": "ECDSA", "hash": "SHA-256" }))
}

fn invalid_key() -> Error {
    Error::Other("Der Schlüssel ist ungültig.".into())
}

fn to_json(value: &JsValue) -> Option<Value> {
    serde_json::from_str(&js_sys::JSON::stringify(value).ok()?.as_string()?).ok()
}

impl Crypto for WebCrypto {
    type Key = CryptoKey;
    type SignKey = CryptoKey;
    type VerifyKey = CryptoKey;

    fn random_bytes(&self, length: usize) -> Vec<u8> {
        let mut bytes = vec![0u8; length];
        crypto().get_random_values_with_u8_array(&mut bytes).expect("random values");
        bytes
    }

    async fn derive_key(&self, passphrase: &str, kdf: &KdfParams) -> Result<CryptoKey, Error> {
        let fail = |_| Error::Other("Der Schlüssel konnte nicht abgeleitet werden.".into());
        let normalized: String = js_sys::JsString::from(passphrase).normalize("NFC").into();
        let salt = base64_to_bytes(&kdf.salt).ok_or(Error::Decryption)?;
        let raw = Uint8Array::from(normalized.as_bytes());
        let material = settle(subtle().import_key_with_str("raw", &raw, "PBKDF2", false, &usages(&["deriveKey"])))
            .await
            .map_err(fail)?;
        let params = with_bytes(
            js_object(&json!({ "name": "PBKDF2", "hash": kdf.hash, "iterations": kdf.iterations })),
            "salt",
            &salt,
        );
        let key = settle(subtle().derive_key_with_object_and_object(
            &params,
            material.unchecked_ref(),
            &js_object(&json!({ "name": "AES-GCM", "length": 256 })),
            false,
            &usages(&["encrypt", "decrypt"]),
        ))
        .await
        .map_err(fail)?;
        Ok(key.unchecked_into())
    }

    async fn encrypt(&self, key: &CryptoKey, iv: &[u8], context: &[u8], plain: &[u8]) -> Result<Vec<u8>, Error> {
        let params =
            with_bytes(with_bytes(js_object(&json!({ "name": "AES-GCM" })), "iv", iv), "additionalData", context);
        let data = settle(subtle().encrypt_with_object_and_js_u8_array(&params, key, &Uint8Array::from(plain)))
            .await
            .map_err(|e| {
            Error::Other(format!("Verschlüsseln fehlgeschlagen: {}", crate::browser::describe_js_error(&e)))
        })?;
        Ok(bytes_of(data))
    }

    async fn decrypt(&self, key: &CryptoKey, iv: &[u8], context: &[u8], data: &[u8]) -> Result<Vec<u8>, Error> {
        let params =
            with_bytes(with_bytes(js_object(&json!({ "name": "AES-GCM" })), "iv", iv), "additionalData", context);
        let plain = settle(subtle().decrypt_with_object_and_js_u8_array(&params, key, &Uint8Array::from(data)))
            .await
            .map_err(|_| Error::Decryption)?;
        Ok(bytes_of(plain))
    }

    async fn generate_signing_key(&self) -> Result<(Value, PublicJwk), Error> {
        let fail = |_| Error::Other("Der Schlüssel konnte nicht erzeugt werden.".into());
        let pair = settle(subtle().generate_key_with_object(&ecdsa(), true, &usages(&["sign", "verify"])))
            .await
            .map_err(fail)?;
        let private: CryptoKey = get(&pair, "privateKey").unchecked_into();
        let jwk = settle(subtle().export_key("jwk", &private)).await.map_err(fail)?;
        let private_jwk = to_json(&jwk).ok_or_else(invalid_key)?;
        let public = PublicJwk::from_private(&private_jwk).ok_or_else(invalid_key)?;
        Ok((private_jwk, public))
    }

    async fn import_sign_key(&self, private_jwk: &Value) -> Result<CryptoKey, Error> {
        let mut jwk = private_jwk.clone();
        let Some(object) = jwk.as_object_mut() else { return Err(invalid_key()) };
        object.insert("key_ops".into(), json!(["sign"]));
        let key = settle(subtle().import_key_with_object("jwk", &js_object(&jwk), &ecdsa(), false, &usages(&["sign"])))
            .await
            .map_err(|_| invalid_key())?;
        Ok(key.unchecked_into())
    }

    async fn import_verify_key(&self, public: &PublicJwk) -> Result<CryptoKey, Error> {
        let jwk = json!({ "kty": public.kty, "crv": public.crv, "x": public.x, "y": public.y });
        let key =
            settle(subtle().import_key_with_object("jwk", &js_object(&jwk), &ecdsa(), false, &usages(&["verify"])))
                .await
                .map_err(|_| invalid_key())?;
        Ok(key.unchecked_into())
    }

    async fn sign(&self, key: &CryptoKey, data: &[u8]) -> Result<Vec<u8>, Error> {
        let signature = settle(subtle().sign_with_object_and_js_u8_array(&sign_params(), key, &Uint8Array::from(data)))
            .await
            .map_err(|_| Error::Other("Signieren fehlgeschlagen.".into()))?;
        Ok(bytes_of(signature))
    }

    async fn verify(&self, key: &CryptoKey, signature: &[u8], data: &[u8]) -> bool {
        let result = settle(subtle().verify_with_object_and_js_u8_array_and_js_u8_array(
            &sign_params(),
            key,
            &Uint8Array::from(signature),
            &Uint8Array::from(data),
        ))
        .await;
        result.is_ok_and(|v| v.as_bool() == Some(true))
    }
}
