//! Passkeys in the browser (WebAuthn with the extension «prf»). What they are
//! for and how the account uses them: `spaces_core::passkey`.

use js_sys::{Array, Function, Object, Reflect, Uint8Array};
use serde_json::json;
use spaces_core::Error;
use spaces_core::crypto::Crypto;
use spaces_core::encoding::{base64_url_to_bytes, bytes_to_base64_url};
use spaces_core::lang::tr;
use spaces_core::passkey::PRF_INPUT;
use spaces_core::trf;
use wasm_bindgen::{JsCast, JsValue};

use crate::browser::{call, get, js_object, window};
use crate::web_crypto::WebCrypto;

/// A passkey the browser just made: its id (base64url) and its secret.
pub struct Created {
    pub credential: String,
    pub secret: Vec<u8>,
}

/// Whether the browser knows passkeys. If the passkey also gives a secret
/// shows only when it is made: that depends on where it is kept.
pub fn supported() -> bool {
    window().is_secure_context() && get(&window(), "PublicKeyCredential").is_function()
}

fn set(object: &JsValue, key: &str, value: &JsValue) {
    Reflect::set(object, &key.into(), value).expect("plain object");
}

fn bytes(data: &[u8]) -> JsValue {
    Uint8Array::from(data).into()
}

fn prf_extension() -> Object {
    let (extensions, prf, eval) = (Object::new(), Object::new(), Object::new());
    set(&eval, "first", &bytes(PRF_INPUT));
    set(&prf, "eval", &eval);
    set(&extensions, "prf", &prf);
    extensions
}

/// Passkeys by their ids, for the browser to exclude or to ask for.
fn descriptors(ids: &[String]) -> JsValue {
    ids.iter()
        .filter_map(|id| base64_url_to_bytes(id))
        .map(|id| {
            let descriptor = js_object(&json!({ "type": "public-key" }));
            set(&descriptor, "id", &bytes(&id));
            JsValue::from(descriptor)
        })
        .collect::<Array>()
        .into()
}

/// `navigator.credentials.<method>({ publicKey })`.
async fn credentials(method: &str, public_key: &Object) -> Result<JsValue, JsValue> {
    let options = Object::new();
    set(&options, "publicKey", public_key);
    call(&get(&window().navigator(), "credentials"), method, &[options.into()]).await
}

fn readable(error: &JsValue) -> Error {
    let name = get(error, "name").as_string().unwrap_or_default();
    Error::Other(match name.as_str() {
        // Also when there is no passkey: browsers do not say which it was.
        "NotAllowedError" | "AbortError" => tr(
            "Abgebrochen, oder auf diesem Gerät ist kein passender Passkey.",
            "Cancelled, or there is no matching passkey on this device.",
        )
        .into(),
        "InvalidStateError" => {
            tr("Hier gibt es für dein Konto schon einen Passkey.", "There is already a passkey for your account here.")
                .into()
        }
        "NotSupportedError" | "ConstraintError" => {
            tr("Dieses Gerät kann keinen passenden Passkey anlegen.", "This device cannot create a suitable passkey.")
                .into()
        }
        _ => trf!(
            "Der Passkey hat nicht geklappt: {}",
            "The passkey did not work: {}",
            crate::browser::describe_js_error(error)
        ),
    })
}

fn no_secret() -> Error {
    Error::Other(
        tr("Dieser Passkey kann nicht verschlüsseln (die Erweiterung «PRF» fehlt), darum geht die Anmeldung damit nicht. \
         Nimm einen anderen Speicherort für Passkeys, z. B. Apple Passwörter oder den Google Passwortmanager, und \
         lösche diesen dort wieder.", "This passkey cannot encrypt (the extension “PRF” is missing), so it cannot be used to sign in. Use another place for passkeys, e.g. Apple Passwords or Google Password Manager, and delete this one there.")
            .into(),
    )
}

/// The results of the extension: whether the passkey can do it, and the secret.
fn prf_results(credential: &JsValue) -> (bool, Option<Vec<u8>>) {
    let results = get(credential, "getClientExtensionResults")
        .dyn_into::<Function>()
        .ok()
        .and_then(|f| f.call0(credential).ok())
        .unwrap_or(JsValue::UNDEFINED);
    let prf = get(&results, "prf");
    let first = get(&get(&prf, "results"), "first");
    let secret = (!first.is_undefined() && !first.is_null()).then(|| Uint8Array::new(&first).to_vec());
    (get(&prf, "enabled").as_bool() == Some(true), secret.filter(|s| s.len() == 32))
}

/// Asks for a passkey and gives its secret. `only`: one of these ids; empty: any for this website.
pub async fn secret(only: &[String]) -> Result<Vec<u8>, Error> {
    // Nobody checks the signature, so the challenge only has to be there.
    let options = js_object(&json!({ "userVerification": "required" }));
    set(&options, "challenge", &bytes(&WebCrypto.random_bytes(32)));
    set(&options, "extensions", &prf_extension());
    if !only.is_empty() {
        set(&options, "allowCredentials", &descriptors(only));
    }
    let credential = credentials("get", &options).await.map_err(|e| readable(&e))?;
    prf_results(&credential).1.ok_or_else(no_secret)
}

/// Makes a passkey for the account. `user_id` stays the same for an account
/// (two passkeys with the same one replace each other in a password manager,
/// hence `existing`, the ids of those the account has).
pub async fn create(user_id: &str, username: &str, existing: &[String]) -> Result<Created, Error> {
    let options = js_object(&json!({
        "rp": { "name": "Startseite" },
        "pubKeyCredParams": [
            { "type": "public-key", "alg": -7 },
            { "type": "public-key", "alg": -8 },
            { "type": "public-key", "alg": -257 },
        ],
        // Found without a username. Always with Face ID, fingerprint or PIN:
        // without them a passkey gives another secret.
        "authenticatorSelection": {
            "residentKey": "required", "requireResidentKey": true, "userVerification": "required",
        },
        "attestation": "none",
    }));
    let user = js_object(&json!({ "name": username, "displayName": username }));
    set(&user, "id", &bytes(user_id.as_bytes()));
    set(&options, "user", &user);
    set(&options, "challenge", &bytes(&WebCrypto.random_bytes(32)));
    set(&options, "excludeCredentials", &descriptors(existing));
    set(&options, "extensions", &prf_extension());
    let credential = credentials("create", &options).await.map_err(|e| readable(&e))?;
    let id = bytes_to_base64_url(&Uint8Array::new(&get(&credential, "rawId")).to_vec());
    let secret = match prf_results(&credential) {
        (_, Some(secret)) => Ok(secret),
        // Some give the secret only when asked for it afterwards.
        (true, None) => secret(std::slice::from_ref(&id)).await,
        (false, None) => Err(no_secret()),
    };
    match secret {
        Ok(secret) => Ok(Created { credential: id, secret }),
        Err(error) => {
            forget(&id).await;
            Err(error)
        }
    }
}

/// Tells the password manager that a passkey no longer works, so it can
/// remove it (where browsers offer that).
pub async fn forget(credential: &str) {
    let class = get(&window(), "PublicKeyCredential");
    let host = window().location().hostname().unwrap_or_default();
    let options = js_object(&json!({ "rpId": host, "credentialId": credential }));
    let _ = call(&class, "signalUnknownCredential", &[options.into()]).await;
}

/// What to call a passkey made here, until the person says otherwise.
pub fn device_name() -> &'static str {
    let agent = window().navigator().user_agent().unwrap_or_default();
    [
        ("iPhone", "iPhone"),
        ("iPad", "iPad"),
        ("Android", "Android"),
        ("Macintosh", "Mac"),
        ("Windows", "Windows"),
        ("Linux", "Linux"),
    ]
    .iter()
    .find(|(mark, _)| agent.contains(mark))
    .map_or("Passkey", |(_, name)| name)
}
