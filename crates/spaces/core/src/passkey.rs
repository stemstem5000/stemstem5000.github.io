//! Signing in with a passkey instead of username and password.
//!
//! Nobody checks a passkey's signature here, there is no server. What counts
//! is its secret (WebAuthn extension «prf»): after Face ID, a fingerprint or
//! a PIN the passkey gives the same 32 random bytes each time, and only on
//! this website. From them come, one way, a file name and a key.
//!
//! The account file lists each passkey under that name with two things
//! encrypted with that key: the account's key, and the login ([`PasskeySecret`]:
//! username and token). The workflow of `app-data` publishes the login under
//! the name, next to the ones of the passwords (see [`crate::account`]). A new
//! browser asks the passkey, fetches the file, and has token and username.
//! Unlike with a password there is nothing to guess, also with the file in hand.
//! An account can do without a password (`remove_password`, or made that way).
//!
//! The keyring holds the passkeys' keys too, so a new token or username gets
//! into every login without asking for each passkey. Who reads the keyring
//! has the account's key already.

use crate::lang::tr;
use serde::{Deserialize, Serialize};

use crate::Error;
use crate::account::{
    ATTEMPTS, Account, AccountFile, LoginSecret, Opened, Proof, Wrapped, account_path, decrypt_keyring, invalid_file,
    list_accounts, load_account, normalize_username, open_with, parse_account_file, save_account, token_fingerprint,
    unwrap_key, wrap_key, write_account,
};
use crate::crypto::{Crypto, decrypt_text, encrypt_text};
use crate::encoding::{base64_to_bytes, bytes_to_base64, hex, is_base64};
use crate::store::DataStore;

/// What the passkey makes its secret from. Never change it: every passkey
/// would give another secret.
pub const PRF_INPUT: &[u8] = b"spaces-passkey:v1";
pub const PASSKEY_LOGIN_FORMAT: &str = "spaces-passkey-login";
pub const MAX_LABEL: usize = 40;

const KEY_WRAP: &str = "spaces-account:passkey";
const LOGIN_CONTEXT: &str = "spaces-passkey-login:v1";

/// A passkey in the account file.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PasskeyWrap {
    /// The name its login is published under, 64 hex digits (see [`PasskeyKeys`]).
    pub name: String,
    /// The account's key, encrypted with the passkey's.
    pub wrapped_key: Wrapped,
    /// The [`PasskeySecret`], encrypted with the passkey's key.
    pub login: Wrapped,
}

impl PasskeyWrap {
    pub(crate) fn is_valid(&self) -> bool {
        let ok = |w: &Wrapped| is_base64(&w.iv) && is_base64(&w.data);
        is_name(&self.name) && ok(&self.wrapped_key) && ok(&self.login)
    }
}

/// A passkey in the keyring.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct KnownPasskey {
    pub name: String,
    /// Its key, 32 bytes base64.
    pub key: String,
    /// The browser's id of the passkey (base64url), so no device makes a second one.
    pub credential: String,
    /// What the person calls it.
    pub label: String,
    /// ISO 8601
    pub created_at: String,
}

/// What a passkey's login holds.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct PasskeySecret {
    pub username: String,
    #[serde(flatten)]
    pub login: LoginSecret,
}

/// What the website publishes for a passkey (built from the account file by the workflow).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PublishedPasskey {
    pub format: String,
    pub format_version: u32,
    pub iv: String,
    pub data: String,
}

/// What comes from a passkey's secret.
#[derive(Clone)]
pub struct PasskeyKeys {
    pub name: String,
    raw: Vec<u8>,
}

fn is_name(name: &str) -> bool {
    name.len() == 64 && name.bytes().all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
}

fn removed() -> Error {
    Error::Other(
        tr("Dieser Passkey gehört zu keinem Konto. Vielleicht wurde er entfernt, oder er ist ganz neu: Dann versuch es \
         in ein paar Minuten noch einmal.", "This passkey does not belong to any account. Perhaps it was removed, or it is brand new: then try again in a few minutes.")
            .into(),
    )
}

/// Name and key from the passkey's secret (32 random bytes, so a hash is
/// enough; the two do not lead to each other).
pub async fn passkey_keys(crypto: &impl Crypto, secret: &[u8]) -> Result<PasskeyKeys, Error> {
    if secret.len() != 32 {
        return Err(Error::Other(
            tr("Der Passkey liefert keinen Schlüssel.", "The passkey does not provide a key.").into(),
        ));
    }
    let name = crypto.sha256(&[b"spaces-passkey-name:v1:", secret].concat()).await?;
    let raw = crypto.sha256(&[b"spaces-passkey-key:v1:", secret].concat()).await?;
    Ok(PasskeyKeys { name: hex(&name), raw })
}

async fn seal<C: Crypto>(crypto: &C, key: &C::Key, secret: &PasskeySecret) -> Result<Wrapped, Error> {
    let plain = serde_json::to_string(secret).expect("secrets serialize");
    let encrypted = encrypt_text(crypto, key, &plain, LOGIN_CONTEXT).await?;
    Ok(Wrapped { iv: encrypted.iv, data: encrypted.data })
}

async fn open<C: Crypto>(crypto: &C, key: &C::Key, login: &Wrapped) -> Result<PasskeySecret, Error> {
    let text = decrypt_text(crypto, key, &login.iv, &login.data, LOGIN_CONTEXT).await?;
    serde_json::from_str(&text).map_err(|_| invalid_file())
}

/// Changes the login of every passkey, e.g. for a new token.
pub(crate) async fn rewrite_logins<C: Crypto>(
    crypto: &C,
    account: &mut Account<C::Key>,
    change: impl Fn(&mut PasskeySecret),
) -> Result<(), Error> {
    for known in &account.keyring.passkeys {
        let Some(wrap) = account.passkeys.iter_mut().find(|p| p.name == known.name) else { continue };
        let key = crypto.import_key(&base64_to_bytes(&known.key).ok_or_else(invalid_file)?).await?;
        let mut secret = open(crypto, &key, &wrap.login).await?;
        change(&mut secret);
        wrap.login = seal(crypto, &key, &secret).await?;
    }
    Ok(())
}

/// What the workflow publishes for the passkey `name` of an account file.
pub fn published_passkey(file: &AccountFile, name: &str) -> Option<PublishedPasskey> {
    let passkey = file.passkeys.iter().find(|p| p.name == name)?;
    Some(PublishedPasskey {
        format: PASSKEY_LOGIN_FORMAT.into(),
        format_version: 1,
        iv: passkey.login.iv.clone(),
        data: passkey.login.data.clone(),
    })
}

/// Username and token from a passkey's published login (`text`).
pub async fn open_published_passkey(
    crypto: &impl Crypto,
    keys: &PasskeyKeys,
    text: &str,
) -> Result<PasskeySecret, Error> {
    let published: PublishedPasskey = serde_json::from_str(text).map_err(|_| removed())?;
    if published.format != PASSKEY_LOGIN_FORMAT || published.format_version != 1 {
        return Err(removed());
    }
    let key = crypto.import_key(&keys.raw).await?;
    let secret =
        open(crypto, &key, &Wrapped { iv: published.iv, data: published.data }).await.map_err(|_| removed())?;
    if secret.login.token.is_empty() || normalize_username(&secret.username).as_ref() != Ok(&secret.username) {
        return Err(removed());
    }
    Ok(secret)
}

pub(crate) async fn open_with_passkey<C: Crypto>(
    store: &impl DataStore,
    crypto: &C,
    username: &str,
    keys: &PasskeyKeys,
) -> Result<Opened<C::Key>, Error> {
    let remote = store.read(&account_path(username)).await?.ok_or_else(removed)?;
    let file = parse_account_file(&remote.text, username)?;
    let wrap = file.passkeys.iter().find(|p| p.name == keys.name).ok_or_else(removed)?;
    let passkey_key = crypto.import_key(&keys.raw).await?;
    let raw = unwrap_key(crypto, &passkey_key, &wrap.wrapped_key, KEY_WRAP).await?;
    let token = open(crypto, &passkey_key, &wrap.login).await.ok().map(|s| s.login);
    let key = crypto.import_key(&raw).await?;
    let keyring = decrypt_keyring(crypto, &key, &file).await?;
    let account = Account {
        username: username.to_owned(),
        key,
        kdf: file.kdf,
        tokens: file.tokens,
        keyring,
        sha: remote.sha,
        wrapped_key: file.wrapped_key,
        recovery: file.recovery,
        login: file.login,
        passkeys: file.passkeys,
        version: file.format_version,
    };
    Ok(Opened { account, upgraded: false, raw, token })
}

/// The account a passkey belongs to, for a device that has a token already.
pub async fn find_passkey_account(store: &impl DataStore, keys: &PasskeyKeys) -> Result<String, Error> {
    for name in list_accounts(store).await? {
        let Some(file) = store.read(&account_path(&name)).await? else { continue };
        if parse_account_file(&file.text, &name).is_ok_and(|f| f.passkeys.iter().any(|p| p.name == keys.name)) {
            return Ok(name);
        }
    }
    Err(removed())
}

/// Opens the account with one of its passkeys. A new token (the old one
/// expired) becomes the account's. The password's login cannot take it
/// without the password and goes: the next page asks for the password (see
/// [`crate::account::enable_login`]).
pub async fn sign_in_with_passkey<C: Crypto>(
    store: &impl DataStore,
    crypto: &C,
    username: &str,
    keys: &PasskeyKeys,
    login: impl Into<LoginSecret>,
) -> Result<Account<C::Key>, Error> {
    let login = login.into();
    let fingerprint = token_fingerprint(crypto, &login.token).await?;
    for _ in 0..ATTEMPTS {
        let Opened { mut account, .. } = open_with_passkey(store, crypto, username, keys).await?;
        if account.tokens.contains(&fingerprint) {
            return Ok(account);
        }
        account.tokens.push(fingerprint.clone());
        account.login = None;
        rewrite_logins(crypto, &mut account, |secret| secret.login = login.clone()).await?;
        let message = format!("Konto {} aktualisiert", account.username);
        match write_account(store, crypto, &mut account, &message).await {
            Err(Error::Conflict) => continue,
            other => other?,
        }
        return Ok(account);
    }
    Err(Error::Conflict)
}

/// Saves an account with passkeys from the first days in the version that
/// apps from before them refuse, so these cannot lose the passkeys.
pub async fn protect_passkeys<C: Crypto>(
    store: &impl DataStore,
    crypto: &C,
    account: &mut Account<C::Key>,
) -> Result<(), Error> {
    if account.is_unprotected() && !account.passkeys.is_empty() {
        save_account(store, crypto, account, |_| {}).await?;
    }
    Ok(())
}

/// A passkey just made in the browser.
#[derive(Clone)]
pub struct NewPasskey {
    pub keys: PasskeyKeys,
    /// See [`KnownPasskey::credential`].
    pub credential: String,
    pub label: String,
    pub created_at: String,
}

/// Puts a passkey into an open account, not saved yet.
pub(crate) async fn put_passkey<C: Crypto>(
    crypto: &C,
    account: &mut Account<C::Key>,
    raw: &[u8],
    new: &NewPasskey,
    login: LoginSecret,
) -> Result<(), Error> {
    let key = crypto.import_key(&new.keys.raw).await?;
    let secret = PasskeySecret { username: account.username.clone(), login };
    let wrap = PasskeyWrap {
        name: new.keys.name.clone(),
        wrapped_key: wrap_key(crypto, &key, raw, KEY_WRAP).await?,
        login: seal(crypto, &key, &secret).await?,
    };
    let label: String = new.label.trim().chars().take(MAX_LABEL).collect();
    let known = KnownPasskey {
        name: new.keys.name.clone(),
        key: bytes_to_base64(&new.keys.raw),
        credential: new.credential.clone(),
        label: if label.is_empty() { "Passkey".into() } else { label },
        created_at: new.created_at.clone(),
    };
    account.passkeys.retain(|p| p.name != wrap.name);
    account.passkeys.push(wrap);
    account.keyring.passkeys.retain(|p| p.name != known.name);
    account.keyring.passkeys.push(known);
    Ok(())
}

/// Puts a passkey into the account. Its login gets the token of the proof's;
/// without one `token`, this device's.
pub async fn add_passkey<C: Crypto>(
    store: &impl DataStore,
    crypto: &C,
    username: &str,
    proof: impl Into<Proof<'_>>,
    new: &NewPasskey,
    token: impl Into<LoginSecret>,
    iterations: u32,
) -> Result<Account<C::Key>, Error> {
    let (proof, token) = (proof.into(), token.into());
    for _ in 0..ATTEMPTS {
        let Opened { mut account, raw, token: kept, .. } =
            open_with(store, crypto, username, proof, iterations).await?;
        put_passkey(crypto, &mut account, &raw, new, kept.unwrap_or_else(|| token.clone())).await?;
        let message = format!("Konto {}: Passkey hinzugefügt", account.username);
        match write_account(store, crypto, &mut account, &message).await {
            Err(Error::Conflict) => continue,
            other => other?,
        }
        return Ok(account);
    }
    Err(Error::Conflict)
}

/// Takes a passkey out of the account, with the key the device keeps.
/// Without a password the last one stays. None if the account is gone.
pub async fn remove_passkey<C: Crypto>(
    store: &impl DataStore,
    crypto: &C,
    username: &str,
    key: C::Key,
    name: &str,
) -> Result<Option<Account<C::Key>>, Error> {
    for _ in 0..ATTEMPTS {
        let Some(mut account) = load_account(store, crypto, username, key.clone()).await? else { return Ok(None) };
        if !account.has_password() && account.passkeys.iter().all(|p| p.name == name) {
            return Err(Error::Other(
                tr(
                    "Das ist dein einziger Passkey, und dein Konto hat kein Passwort. Füg zuerst einen anderen hinzu.",
                    "This is your only passkey, and your account has no password. Add another one first.",
                )
                .into(),
            ));
        }
        account.passkeys.retain(|p| p.name != name);
        account.keyring.passkeys.retain(|p| p.name != name);
        let message = format!("Konto {}: Passkey entfernt", account.username);
        match write_account(store, crypto, &mut account, &message).await {
            Err(Error::Conflict) => continue,
            other => other?,
        }
        return Ok(Some(account));
    }
    Err(Error::Conflict)
}
