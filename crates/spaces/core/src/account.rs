//! A person's account: a username, a password and a keyring with the key
//! of every space the person belongs to, in every app. One file per person
//! in the data repository (`users/<name>.json`).
//!
//! The keyring is encrypted with the account's own random key. That key is
//! stored twice in the file: encrypted with a key derived from the password,
//! and encrypted with a key derived from the recovery key (a code the person
//! writes down). So a new password needs no new keyring, and a forgotten one
//! can be replaced with the recovery key. Nobody else can read the keyring,
//! not even the admin. Accounts of the first version (`formatVersion` 1)
//! encrypted the keyring with the password's key directly; signing in with
//! the password brings them to the current version.
//!
//! The admin gives each person their own token. The file keeps a fingerprint
//! of each token that belongs to the account (SHA-256, not the token), so a
//! device that opens the person's link again finds the account and only asks
//! for the password. The token itself is not stored in the account in the
//! clear: only inside `login`, encrypted with the password's key.
//!
//! `login` lets a new browser sign in with username and password alone. A
//! workflow in the data repository publishes it (and nothing else of the file)
//! on the website, under a name derived slowly from username and password
//! (see [`login_name`]); the website lists no files. So nobody finds the file
//! without the password, and nothing can be tried offline: every guess of
//! name and password is a request to the website. Who has a token could read
//! the account files all along; for them a new password must be hard to guess
//! too (see [`new_password_problem`]). Accounts whose password is weaker get
//! no `login` until they choose a new one. Logins of the first days had no
//! name (not published): entering the password once gives them one.

use crate::lang::tr;
use crate::trf;
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::Error;
use crate::crypto::{Crypto, KdfParams, decrypt_text, encrypt_text, new_kdf_params};
use crate::encoding::{base64_to_bytes, bytes_to_base64, hex, is_base64};
use crate::invites::{KnownPerson, merge_people};
use crate::passkey::{
    KnownPasskey, NewPasskey, PasskeyKeys, PasskeyWrap, open_with_passkey, put_passkey, rewrite_logins,
};
use crate::pictures::Picture;
use crate::space::{Cipher, Member};
use crate::store::DataStore;
use crate::validation::is_hex_id;

pub const ACCOUNTS_DIR: &str = "users";
pub const ACCOUNT_FORMAT: &str = "spaces-account";
/// The newest version. Version 4 is written for accounts that have or had a
/// profile picture, version 3 for others with passkeys, else version 2; version 1 is still read (see the module's documentation).
///
/// An app from before a new field would drop it when saving. So whatever is
/// added to the file or the keyring gets a new version: older apps refuse to
/// open it, and lose nothing, until they have loaded their new version.
pub const ACCOUNT_FORMAT_VERSION: u32 = 4;
/// PBKDF2 rounds for the recovery key: it is random and long, so few suffice.
pub const RECOVERY_ITERATIONS: u32 = 10_000;
pub const MIN_USERNAME: usize = 2;
/// Where the website serves the published logins, from its root.
pub const LOGIN_PATH: &str = "/app-data/login";
pub const LOGIN_FORMAT: &str = "spaces-login";
pub const MAX_USERNAME: usize = 30;

/// The accounts that see the admin area. Only who can change this code (the
/// website's repository) decides it. Anyone with a token can still read and
/// remove files through GitHub directly: this keeps the admin pages from the
/// curious and from mistakes, it is no lock.
pub const ADMINS: [&str; 1] = [crate::app::OWNER];

/// Whether this account sees the admin area.
pub fn is_admin(username: &str) -> bool {
    ADMINS.contains(&username)
}

/// Lower case, `a-z`, `0-9`, `.`, `_` and `-`, starting with a letter or digit.
pub fn normalize_username(input: &str) -> Result<String, Error> {
    let name = input.trim().to_lowercase();
    let length = name.chars().count();
    if !(MIN_USERNAME..=MAX_USERNAME).contains(&length) {
        return Err(Error::Other(trf!(
            "Der Benutzername braucht {MIN_USERNAME} bis {MAX_USERNAME} Zeichen.",
            "The username needs {MIN_USERNAME} to {MAX_USERNAME} characters."
        )));
    }
    let allowed = name.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || matches!(c, '.' | '_' | '-'));
    if !allowed || !name.starts_with(|c: char| c.is_ascii_alphanumeric()) {
        return Err(Error::Other(
            tr(
                "Der Benutzername darf nur Buchstaben a–z, Ziffern, Punkt, Bindestrich und Unterstrich enthalten.",
                "The username can only contain the letters a–z, digits, dots, hyphens and underscores.",
            )
            .into(),
        ));
    }
    Ok(name)
}

pub fn account_path(username: &str) -> String {
    format!("{ACCOUNTS_DIR}/{username}.json")
}

/// What the file shows without the password: who, which tokens, how to derive the key.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AccountFile {
    pub format: String,
    pub format_version: u32,
    pub username: String,
    /// Fingerprints of the tokens that belong to this account (see [`token_fingerprint`]).
    pub tokens: Vec<String>,
    /// How the password's key is derived; None without a password (version 3).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub kdf: Option<KdfParams>,
    /// The account's key, encrypted with the password's key (version 2).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub wrapped_key: Option<Wrapped>,
    /// The account's key, encrypted with the recovery key's (version 2).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub recovery: Option<RecoveryWrap>,
    /// The token and its expiry ([`LoginSecret`]), encrypted with the password's key.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub login: Option<Login>,
    /// The passkeys that open the account too (see [`crate::passkey`]).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub passkeys: Vec<PasskeyWrap>,
    /// The keyring: encrypted with the account's key (version 1: with the password's).
    pub cipher: Cipher,
    pub data: String,
}

/// A key encrypted with another one (AES-GCM), both base64.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Wrapped {
    pub iv: String,
    pub data: String,
}

/// The account's key, encrypted with a key derived from the recovery key.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct RecoveryWrap {
    pub kdf: KdfParams,
    pub iv: String,
    pub data: String,
}

/// A space in the keyring.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct KeyringEntry {
    /// The app's folder in the data repository (`budget`, `meals`, …).
    pub app: String,
    pub id: String,
    /// The space's key, 32 bytes base64; empty once removed.
    pub key: String,
    /// The salt in the space's file the key belongs to: a new key means a new salt.
    pub salt: String,
    #[serde(default)]
    pub name: String,
    /// When the entry last changed, ISO 8601: the newer one wins when two devices change it.
    pub updated_at: String,
    /// Removed from the account; kept so another device's older copy does not bring it back.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub removed: bool,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Keyring {
    #[serde(default)]
    pub spaces: Vec<KeyringEntry>,
    /// Names the account in the spaces' lists of members, also after a new username.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub account_id: String,
    /// The recovery key, so the person can look it up again (see [`show_recovery_key`]).
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub recovery_key: String,
    /// The public keys of people this account dealt with (see [`crate::invites`]).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub people: Vec<KnownPerson>,
    /// The account's passkeys. They change only together with the file's own
    /// list, on its newest version: when merging, the stored ones count.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub passkeys: Vec<KnownPasskey>,
    /// How often the person signed in with a passkey while the account had a
    /// password: after a few times the app takes the password out.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub passkey_sign_ins: u32,
    /// The person's profile picture (see [`crate::pictures`]).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub picture: Option<Picture>,
    /// When the picture was last set or removed, ISO 8601: the newer one wins when merging.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub picture_at: String,
}

fn is_zero(count: &u32) -> bool {
    *count == 0
}

impl Keyring {
    /// The spaces of an app that are in the account.
    pub fn spaces_of<'a>(&'a self, app: &'a str) -> impl Iterator<Item = &'a KeyringEntry> + 'a {
        self.spaces.iter().filter(move |e| e.app == app && !e.removed)
    }

    pub fn get(&self, app: &str, id: &str) -> Option<&KeyringEntry> {
        self.spaces.iter().find(|e| e.app == app && e.id == id && !e.removed)
    }

    /// Adds the space or replaces its entry.
    pub fn put(&mut self, entry: KeyringEntry) {
        self.spaces.retain(|e| !(e.app == entry.app && e.id == entry.id));
        self.spaces.push(entry);
    }

    pub fn remove(&mut self, app: &str, id: &str, now: &str) {
        for entry in self.spaces.iter_mut().filter(|e| e.app == app && e.id == id) {
            entry.removed = true;
            entry.key.clear();
            entry.updated_at = now.to_owned();
        }
    }

    /// Changes the name the account shows for a space; true if it changed.
    pub fn rename(&mut self, app: &str, id: &str, name: &str, now: &str) -> bool {
        let Some(entry) = self.spaces.iter_mut().find(|e| e.app == app && e.id == id && !e.removed) else {
            return false;
        };
        if entry.name == name {
            return false;
        }
        entry.name = name.to_owned();
        entry.updated_at = now.to_owned();
        true
    }
}

/// Both devices' keyrings in one: of two entries for the same space, the newer
/// wins. Id and recovery key come from the stored file (`theirs`), which also
/// holds the matching encrypted key; mine only fill in what it lacks.
pub fn merge_keyrings(theirs: &Keyring, mine: &Keyring) -> Keyring {
    let mut merged = theirs.clone();
    for entry in &mine.spaces {
        let newer = merged
            .spaces
            .iter()
            .find(|e| e.app == entry.app && e.id == entry.id)
            .is_none_or(|e| entry.updated_at >= e.updated_at);
        if newer {
            merged.put(entry.clone());
        }
    }
    if merged.account_id.is_empty() {
        merged.account_id = mine.account_id.clone();
    }
    if mine.picture_at > theirs.picture_at {
        merged.picture = mine.picture.clone();
        merged.picture_at = mine.picture_at.clone();
    }
    merged.people = merge_people(&theirs.people, &mine.people);
    merged
}

/// A signed-in account.
#[derive(Clone, Debug)]
pub struct Account<K> {
    pub username: String,
    /// The account's key (version 1: the password's key).
    pub key: K,
    /// None without a password.
    pub kdf: Option<KdfParams>,
    pub tokens: Vec<String>,
    pub keyring: Keyring,
    /// sha of the file that was read, to write the next version.
    pub sha: String,
    /// The account's key encrypted with the password's; None in version 1 and without a password.
    pub wrapped_key: Option<Wrapped>,
    pub recovery: Option<RecoveryWrap>,
    /// See [`AccountFile::login`]; None while the password is too weak to publish it.
    pub login: Option<Login>,
    pub passkeys: Vec<PasskeyWrap>,
    /// The version of the file that was read.
    pub version: u32,
}

/// The encrypted token and the name it is published under.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Login {
    /// See [`login_name`]; empty in logins of the first days, which are not published.
    #[serde(default)]
    pub name: String,
    pub iv: String,
    pub data: String,
}

impl Login {
    /// Whether the website publishes it.
    pub fn is_published(&self) -> bool {
        self.name.len() == 64 && self.name.bytes().all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
    }
}

/// What `login` holds: the token a new browser takes over, and when it expires.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct LoginSecret {
    pub token: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub expires: Option<String>,
}

impl From<&str> for LoginSecret {
    fn from(token: &str) -> Self {
        Self { token: token.trim().to_owned(), expires: None }
    }
}

/// What the website publishes for an account (built from its file by the workflow).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PublishedLogin {
    pub format: String,
    pub format_version: u32,
    pub kdf: KdfParams,
    pub iv: String,
    pub data: String,
}

impl<K> Account<K> {
    /// How the account appears in a space's list of members; None before it has an id.
    pub fn member(&self) -> Option<Member> {
        (!self.keyring.account_id.is_empty()).then(|| Member {
            id: self.keyring.account_id.clone(),
            name: self.username.clone(),
            key: None,
            picture: self.keyring.picture.clone(),
        })
    }

    /// Whether it opens with a password. An account without one has passkeys.
    pub fn has_password(&self) -> bool {
        self.wrapped_key.is_some() || self.passkeys.is_empty()
    }

    fn next_version(&self) -> u32 {
        if !self.keyring.picture_at.is_empty() {
            return 4;
        }
        match (&self.wrapped_key, self.passkeys.is_empty()) {
            (_, false) => 3,
            (Some(_), true) => 2,
            (None, true) => 1,
        }
    }

    /// Whether an app from before passkeys could still save it, and lose them.
    pub fn is_unprotected(&self) -> bool {
        self.version < self.next_version()
    }
}

/// A token's fingerprint: identifies it without revealing it.
pub async fn token_fingerprint(crypto: &impl Crypto, token: &str) -> Result<String, Error> {
    Ok(hex(&crypto.sha256(format!("spaces-token:{}", token.trim()).as_bytes()).await?))
}

fn context(version: u32, username: &str) -> String {
    format!("{ACCOUNT_FORMAT}:v{version}:{username}")
}

const PASSWORD_WRAP: &str = "spaces-account:password";

fn login_context(username: &str) -> String {
    format!("{LOGIN_FORMAT}:v1:{username}")
}

/// The name the login of `username` is published under: PBKDF2 of the
/// password, with a salt from the username, as many rounds as the password's
/// key ([`crate::crypto::DEFAULT_ITERATIONS`] in the apps), so it is no faster
/// to guess the password through the name. 64 hex digits.
pub async fn login_name(
    crypto: &impl Crypto,
    username: &str,
    password: &str,
    iterations: u32,
) -> Result<String, Error> {
    let salt = crypto.sha256(format!("{LOGIN_FORMAT}-name:{username}").as_bytes()).await?;
    let kdf = KdfParams {
        name: "PBKDF2".into(),
        hash: "SHA-256".into(),
        iterations,
        salt: bytes_to_base64(&salt),
        random: false,
    };
    Ok(hex(&crypto.derive_bits(password, &kdf).await?))
}

/// The encrypted token, published under the name from username and password.
async fn make_login<C: Crypto>(
    crypto: &C,
    key: &C::Key,
    username: &str,
    password: &str,
    secret: &LoginSecret,
    iterations: u32,
) -> Result<Login, Error> {
    let plain = serde_json::to_string(secret).expect("secrets serialize");
    let encrypted = encrypt_text(crypto, key, &plain, &login_context(username)).await?;
    let name = login_name(crypto, username, password, iterations).await?;
    Ok(Login { name, iv: encrypted.iv, data: encrypted.data })
}

pub(crate) async fn unwrap_login<C: Crypto>(
    crypto: &C,
    key: &C::Key,
    username: &str,
    login: &Login,
) -> Result<LoginSecret, Error> {
    let text = decrypt_text(crypto, key, &login.iv, &login.data, &login_context(username)).await?;
    let secret: LoginSecret = serde_json::from_str(&text).map_err(|_| invalid_file())?;
    if secret.token.is_empty() { Err(invalid_file()) } else { Ok(secret) }
}

/// The token in a published login (`text`), with username and password. The
/// same message as a wrong password for anything that does not fit.
pub async fn open_published_login(
    crypto: &impl Crypto,
    username: &str,
    password: &str,
    text: &str,
) -> Result<LoginSecret, Error> {
    let username = normalize_username(username).map_err(|_| wrong_password())?;
    let published: PublishedLogin = serde_json::from_str(text).map_err(|_| wrong_password())?;
    let valid = published.format == LOGIN_FORMAT
        && published.format_version == 1
        && kdf_ok(&published.kdf)
        && is_base64(&published.iv)
        && is_base64(&published.data);
    if !valid {
        return Err(wrong_password());
    }
    let key = crypto.derive_key(password, &published.kdf).await?;
    let login = Login { name: String::new(), iv: published.iv, data: published.data };
    unwrap_login(crypto, &key, &username, &login).await.map_err(|_| wrong_password())
}

/// What the workflow publishes for an account file: the name and the file's
/// text. None without a login, or for one of the first days without a name.
pub fn published_login(file: &AccountFile) -> Option<(String, PublishedLogin)> {
    let login = file.login.as_ref().filter(|l| l.is_published())?;
    let published = PublishedLogin {
        format: LOGIN_FORMAT.into(),
        format_version: 1,
        kdf: file.kdf.clone()?,
        iv: login.iv.clone(),
        data: login.data.clone(),
    };
    Some((login.name.clone(), published))
}
const RECOVERY_WRAP: &str = "spaces-account:recovery";

pub(crate) fn invalid_file() -> Error {
    Error::Other(tr("Die Kontodatei ist beschädigt.", "The account file is damaged.").into())
}

fn kdf_ok(kdf: &KdfParams) -> bool {
    kdf.name == "PBKDF2"
        && kdf.hash == "SHA-256"
        && (1000..=10_000_000).contains(&kdf.iterations)
        && is_base64(&kdf.salt)
}

pub fn parse_account_file(text: &str, username: &str) -> Result<AccountFile, Error> {
    let raw: Value = serde_json::from_str(text).map_err(|_| invalid_file())?;
    if raw.get("formatVersion").and_then(Value::as_u64).is_some_and(|v| v > u64::from(ACCOUNT_FORMAT_VERSION)) {
        return Err(Error::Other(
            tr(
                "Dein Konto wurde mit einer neueren Version der App gespeichert. Lade die App neu.",
                "Your account was saved with a newer version of the app. Reload the app.",
            )
            .into(),
        ));
    }
    let file: AccountFile = serde_json::from_value(raw).map_err(|_| invalid_file())?;
    let versioned = match file.format_version {
        1 => {
            file.kdf.is_some()
                && file.wrapped_key.is_none()
                && file.recovery.is_none()
                && file.login.is_none()
                && file.passkeys.is_empty()
        }
        // The password's parts are all there or none; without a password there are passkeys and a recovery key.
        2..=4 => {
            file.wrapped_key.as_ref().is_none_or(|w| is_base64(&w.iv) && is_base64(&w.data))
                && file.kdf.is_some() == file.wrapped_key.is_some()
                && (file.wrapped_key.is_some()
                    || (file.format_version >= 3
                        && file.login.is_none()
                        && file.recovery.is_some()
                        && !file.passkeys.is_empty()))
                && file.recovery.as_ref().is_none_or(|r| kdf_ok(&r.kdf) && is_base64(&r.iv) && is_base64(&r.data))
                && file
                    .login
                    .as_ref()
                    .is_none_or(|l| is_base64(&l.iv) && is_base64(&l.data) && (l.name.is_empty() || l.is_published()))
                && file.passkeys.iter().all(PasskeyWrap::is_valid)
        }
        _ => false,
    };
    let valid = file.format == ACCOUNT_FORMAT
        && versioned
        && file.username == username
        && file.tokens.iter().all(|t| t.len() == 64 && t.bytes().all(|b| b.is_ascii_hexdigit()))
        && file.kdf.as_ref().is_none_or(kdf_ok)
        && file.cipher.name == "AES-GCM"
        && is_base64(&file.cipher.iv)
        && is_base64(&file.data);
    if valid { Ok(file) } else { Err(invalid_file()) }
}

fn checked_keyring(keyring: Keyring) -> Result<Keyring, Error> {
    let valid = keyring.spaces.iter().all(|e| {
        is_hex_id(&e.id)
            && !e.app.is_empty()
            && (e.removed || base64_to_bytes(&e.key).is_some_and(|k| k.len() == 32))
            && is_base64(&e.salt)
    }) && (keyring.account_id.is_empty() || is_hex_id(&keyring.account_id))
        && keyring.picture.as_ref().is_none_or(Picture::is_valid);
    if valid { Ok(keyring) } else { Err(invalid_file()) }
}

pub(crate) async fn decrypt_keyring<C: Crypto>(crypto: &C, key: &C::Key, file: &AccountFile) -> Result<Keyring, Error> {
    let context = context(file.format_version, &file.username);
    let text = decrypt_text(crypto, key, &file.cipher.iv, &file.data, &context).await?;
    checked_keyring(serde_json::from_str(&text).map_err(|_| invalid_file())?)
}

pub(crate) async fn unwrap_key<C: Crypto>(
    crypto: &C,
    key: &C::Key,
    wrapped: &Wrapped,
    context: &str,
) -> Result<Vec<u8>, Error> {
    let iv = base64_to_bytes(&wrapped.iv).ok_or(Error::Decryption)?;
    let data = base64_to_bytes(&wrapped.data).ok_or(Error::Decryption)?;
    let raw = crypto.decrypt(key, &iv, context.as_bytes(), &data).await?;
    if raw.len() == 32 { Ok(raw) } else { Err(invalid_file()) }
}

pub(crate) async fn wrap_key<C: Crypto>(crypto: &C, key: &C::Key, raw: &[u8], context: &str) -> Result<Wrapped, Error> {
    let iv = crypto.random_bytes(12);
    let data = crypto.encrypt(key, &iv, context.as_bytes(), raw).await?;
    Ok(Wrapped { iv: bytes_to_base64(&iv), data: bytes_to_base64(&data) })
}

async fn account_text_with<C: Crypto>(crypto: &C, account: &Account<C::Key>) -> Result<String, Error> {
    let version = account.next_version();
    let plain = serde_json::to_string(&account.keyring).expect("keyrings serialize");
    let encrypted = encrypt_text(crypto, &account.key, &plain, &context(version, &account.username)).await?;
    let file = AccountFile {
        format: ACCOUNT_FORMAT.into(),
        format_version: version,
        username: account.username.clone(),
        tokens: account.tokens.clone(),
        kdf: account.kdf.clone(),
        wrapped_key: account.wrapped_key.clone(),
        recovery: account.recovery.clone(),
        login: account.login.clone(),
        passkeys: account.passkeys.clone(),
        cipher: Cipher { name: "AES-GCM".into(), iv: encrypted.iv },
        data: encrypted.data,
    };
    Ok(format!("{}\n", serde_json::to_string_pretty(&file).expect("files serialize")))
}

/// The username of the account `token` belongs to; None if it belongs to none.
pub async fn find_account(store: &impl DataStore, crypto: &impl Crypto, token: &str) -> Result<Option<String>, Error> {
    let fingerprint = token_fingerprint(crypto, token).await?;
    for name in list_accounts(store).await? {
        let Some(file) = store.read(&account_path(&name)).await? else { continue };
        if parse_account_file(&file.text, &name).is_ok_and(|f| f.tokens.contains(&fingerprint)) {
            return Ok(Some(name));
        }
    }
    Ok(None)
}

/// Whether an account has a password, and whether it has passkeys, as its file shows.
pub async fn ways_in(store: &impl DataStore, username: &str) -> Result<(bool, bool), Error> {
    let Some(remote) = store.read(&account_path(username)).await? else { return Ok((true, true)) };
    let file = parse_account_file(&remote.text, username)?;
    Ok((file.kdf.is_some(), !file.passkeys.is_empty()))
}

/// The usernames of all accounts.
pub async fn list_accounts(store: &impl DataStore) -> Result<Vec<String>, Error> {
    Ok(store
        .list(ACCOUNTS_DIR)
        .await?
        .into_iter()
        .filter(|e| e.kind == crate::store::EntryType::File)
        .filter_map(|e| e.name.strip_suffix(".json").map(str::to_owned))
        .filter(|name| normalize_username(name).as_deref() == Ok(name.as_str()))
        .collect())
}

/// Words and names that make up many guessed passwords; inside a password they count for nothing.
const COMMON: [&str; 44] = [
    "passwort",
    "password",
    "kennwort",
    "geheim",
    "secret",
    "qwertz",
    "qwerty",
    "asdf",
    "yxcv",
    "zxcv",
    "hallo",
    "hello",
    "admin",
    "login",
    "welcome",
    "willkommen",
    "test",
    "iloveyou",
    "ichliebedich",
    "liebe",
    "schatz",
    "sommer",
    "winter",
    "herbst",
    "frühling",
    "fruehling",
    "sonne",
    "summer",
    "monkey",
    "dragon",
    "master",
    "letmein",
    "football",
    "fussball",
    "schweiz",
    "berlin",
    "zürich",
    "zuerich",
    "bern",
    "basel",
    "luzern",
    "abc",
    "123",
    "000",
];

/// Shortest password: [`MIN_STRONG`] with three kinds of characters (lower
/// case, upper case, digits, others), else [`MIN_LONG`], e.g. four words.
pub const MIN_STRONG: usize = 12;
pub const MIN_LONG: usize = 16;

/// What is wrong with a new password for `username`; None if it is hard
/// enough to guess. Counts only what is left after common words, the
/// username, years, repeated characters and runs like «abc» or «321».
pub fn new_password_problem(password: &str, username: &str) -> Option<String> {
    let length = password.chars().count();
    let kinds = [
        password.chars().any(|c| c.is_lowercase()),
        password.chars().any(|c| c.is_uppercase()),
        password.chars().any(|c| c.is_ascii_digit()),
        password.chars().any(|c| !c.is_alphanumeric()),
    ]
    .iter()
    .filter(|k| **k)
    .count();
    let needed = if kinds >= 3 { MIN_STRONG } else { MIN_LONG };
    if length < needed {
        return Some(trf!(
            "Das Passwort braucht mindestens {MIN_LONG} Zeichen (z. B. vier zufällige Wörter), oder {MIN_STRONG} \
             mit Gross- und Kleinbuchstaben, Ziffern und Zeichen.",
            "The password needs at least {MIN_LONG} characters (e.g. four random words), or {MIN_STRONG} with upper and lower case letters, digits and symbols."
        ));
    }
    let mut rest = password.to_lowercase();
    let username = username.trim().to_lowercase();
    if username.chars().count() >= 3 {
        rest = rest.replace(&username, "");
    }
    for word in COMMON {
        rest = rest.replace(word, "");
    }
    let chars: Vec<char> = rest.chars().collect();
    let mut kept = Vec::new();
    let mut i = 0;
    while i < chars.len() {
        // A year like 1987 or 2024.
        let year = chars.len() >= i + 4
            && chars[i..i + 4].iter().all(char::is_ascii_digit)
            && matches!((chars[i], chars[i + 1]), ('1', '9') | ('2', '0'));
        if year {
            i += 4;
            continue;
        }
        let c = chars[i];
        let previous = i.checked_sub(1).map(|p| chars[p]);
        let repeated = previous == Some(c);
        let run =
            c.is_alphanumeric() && previous.is_some_and(|p| p.is_alphanumeric() && (p as i64 - c as i64).abs() == 1);
        if !repeated && !run {
            kept.push(c);
        }
        i += 1;
    }
    (kept.len() < needed).then(|| {
        tr("Das Passwort ist zu leicht zu erraten: Es besteht zu viel aus bekannten Wörtern, Jahreszahlen, \
         Wiederholungen oder Folgen wie «abc». Nimm z. B. vier zufällige Wörter, oder lass deinen \
         Passwortmanager eines erzeugen.", "The password is too easy to guess: too much of it consists of known words, years, repetitions or sequences like “abc”. Use four random words, for example, or let your password manager create one.")
            .to_owned()
    })
}

/// A new password: see [`new_password_problem`].
pub fn new_password_ok(password: &str, username: &str) -> Result<(), Error> {
    new_password_problem(password, username).map_or(Ok(()), |problem| Err(Error::Other(problem)))
}

// The recovery key: 20 random bytes, written as 32 characters in groups of
// four (Crockford's base 32: no I, L, O or U, so nothing looks alike).

const RECOVERY_ALPHABET: &[u8; 32] = b"0123456789ABCDEFGHJKMNPQRSTVWXYZ";

/// A new recovery key, e.g. `7K2M-…` (eight groups of four).
pub fn new_recovery_key(crypto: &impl Crypto) -> String {
    let bytes = crypto.random_bytes(20);
    let mut bits: u64 = 0;
    let mut count = 0;
    let mut chars = String::new();
    for byte in bytes {
        bits = (bits << 8) | u64::from(byte);
        count += 8;
        while count >= 5 {
            count -= 5;
            chars.push(RECOVERY_ALPHABET[((bits >> count) & 31) as usize] as char);
        }
    }
    chars.as_bytes().chunks(4).map(|c| String::from_utf8_lossy(c).into_owned()).collect::<Vec<_>>().join("-")
}

/// The recovery key as typed: case, spaces and dashes do not matter, and
/// letters that look like digits count as them.
pub fn normalize_recovery_key(input: &str) -> String {
    input
        .chars()
        .filter(char::is_ascii_alphanumeric)
        .map(|c| match c.to_ascii_uppercase() {
            'O' => '0',
            'I' | 'L' => '1',
            c => c,
        })
        .collect()
}

async fn recovery_wrap<C: Crypto>(
    crypto: &C,
    recovery_key: &str,
    raw: &[u8],
    iterations: u32,
) -> Result<RecoveryWrap, Error> {
    let kdf = new_kdf_params(crypto, iterations.min(RECOVERY_ITERATIONS));
    let key = crypto.derive_key(&normalize_recovery_key(recovery_key), &kdf).await?;
    let wrapped = wrap_key(crypto, &key, raw, RECOVERY_WRAP).await?;
    Ok(RecoveryWrap { kdf, iv: wrapped.iv, data: wrapped.data })
}

async fn set_password<C: Crypto>(
    crypto: &C,
    account: &mut Account<C::Key>,
    raw: &[u8],
    password: &str,
    iterations: u32,
    login: Option<&LoginSecret>,
) -> Result<(), Error> {
    new_password_ok(password, &account.username)?;
    let kdf = new_kdf_params(crypto, iterations);
    let key = crypto.derive_key(password, &kdf).await?;
    account.wrapped_key = Some(wrap_key(crypto, &key, raw, PASSWORD_WRAP).await?);
    account.kdf = Some(kdf);
    account.login = match login {
        Some(secret) => Some(make_login(crypto, &key, &account.username, password, secret, iterations).await?),
        None => None,
    };
    Ok(())
}

async fn set_recovery<C: Crypto>(
    crypto: &C,
    account: &mut Account<C::Key>,
    raw: &[u8],
    iterations: u32,
) -> Result<(), Error> {
    let recovery_key = new_recovery_key(crypto);
    account.recovery = Some(recovery_wrap(crypto, &recovery_key, raw, iterations).await?);
    account.keyring.recovery_key = recovery_key;
    Ok(())
}

/// An account with a password, as the apps made them until 2026-12-25. Only
/// for tests: new accounts have passkeys alone (see
/// [`create_account_with_passkey`]).
#[cfg(feature = "test-support")]
pub async fn create_account<C: Crypto>(
    store: &impl DataStore,
    crypto: &C,
    username: &str,
    password: &str,
    login: impl Into<LoginSecret>,
    iterations: u32,
) -> Result<Account<C::Key>, Error> {
    let login = login.into();
    let username = normalize_username(username)?;
    new_password_ok(password, &username)?;
    let (mut account, raw) = blank_account(store, crypto, username, &login).await?;
    set_password(crypto, &mut account, &raw, password, iterations, Some(&login)).await?;
    set_recovery(crypto, &mut account, &raw, iterations).await?;
    account.keyring.account_id = crypto.random_hex(8);
    write_new(store, crypto, account).await
}

/// A new account for the person `login`'s token was made for. It opens with a
/// passkey and never gets a password. A token that already belongs to an
/// account makes no second one.
/// `account_id`: the one the passkey was made for ([`Crypto::random_hex`] of 8 bytes).
pub async fn create_account_with_passkey<C: Crypto>(
    store: &impl DataStore,
    crypto: &C,
    username: &str,
    account_id: &str,
    passkey: &NewPasskey,
    login: impl Into<LoginSecret>,
    iterations: u32,
) -> Result<Account<C::Key>, Error> {
    let login = login.into();
    let username = normalize_username(username)?;
    let (mut account, raw) = blank_account(store, crypto, username, &login).await?;
    account.keyring.account_id = account_id.to_owned();
    set_recovery(crypto, &mut account, &raw, iterations).await?;
    put_passkey(crypto, &mut account, &raw, passkey, login).await?;
    write_new(store, crypto, account).await
}

/// An account with a new key and nothing that opens it yet; and the key's raw bytes.
async fn blank_account<C: Crypto>(
    store: &impl DataStore,
    crypto: &C,
    username: String,
    login: &LoginSecret,
) -> Result<(Account<C::Key>, Vec<u8>), Error> {
    if let Some(owner) = find_account(store, crypto, &login.token).await? {
        return Err(Error::Other(trf!(
            "Zu diesem Zugang gibt es schon das Konto «{owner}». Melde dich damit an.",
            "This access already belongs to the account “{owner}”. Sign in with it."
        )));
    }
    let raw = crypto.random_bytes(32);
    let account = Account {
        username,
        key: crypto.import_key(&raw).await?,
        kdf: None,
        tokens: vec![token_fingerprint(crypto, &login.token).await?],
        keyring: Keyring::default(),
        sha: String::new(),
        wrapped_key: None,
        recovery: None,
        login: None,
        passkeys: vec![],
        version: ACCOUNT_FORMAT_VERSION,
    };
    Ok((account, raw))
}

async fn write_new<C: Crypto>(
    store: &impl DataStore,
    crypto: &C,
    mut account: Account<C::Key>,
) -> Result<Account<C::Key>, Error> {
    let text = account_text_with(crypto, &account).await?;
    let message = format!("Konto {} angelegt", account.username);
    account.sha = match store.write(&account_path(&account.username), &text, None, &message).await {
        Ok(sha) => sha,
        Err(Error::Conflict) => {
            return Err(Error::Other(
                tr("Diesen Benutzernamen gibt es schon.", "This username is already taken.").into(),
            ));
        }
        Err(error) => return Err(error),
    };
    Ok(account)
}

fn wrong_password() -> Error {
    Error::Other(tr("Benutzername oder Passwort stimmt nicht.", "Wrong username or password.").into())
}

/// What shows that it is the person who changes something in the settings:
/// the device alone could be an unlocked phone in someone else's hand.
#[derive(Clone, Copy)]
pub enum Proof<'a> {
    Password(&'a str),
    Passkey(&'a PasskeyKeys),
}

impl<'a> From<&'a str> for Proof<'a> {
    fn from(password: &'a str) -> Self {
        Self::Password(password)
    }
}

impl<'a> From<&'a PasskeyKeys> for Proof<'a> {
    fn from(keys: &'a PasskeyKeys) -> Self {
        Self::Passkey(keys)
    }
}

/// An account opened with a [`Proof`].
pub(crate) struct Opened<K> {
    pub account: Account<K>,
    /// It was brought to the current version and must be saved.
    pub upgraded: bool,
    /// The raw bytes of the account's key.
    pub raw: Vec<u8>,
    /// The token in the login of the password or the passkey.
    pub token: Option<LoginSecret>,
}

pub(crate) async fn open_with<C: Crypto>(
    store: &impl DataStore,
    crypto: &C,
    username: &str,
    proof: Proof<'_>,
    iterations: u32,
) -> Result<Opened<C::Key>, Error> {
    match proof {
        Proof::Passkey(keys) => open_with_passkey(store, crypto, username, keys).await,
        Proof::Password(password) => {
            let (account, upgraded, key) = open_with_password(store, crypto, username, password, iterations).await?;
            let wrapped = account.wrapped_key.as_ref().ok_or_else(invalid_file)?;
            let raw = unwrap_key(crypto, &key, wrapped, PASSWORD_WRAP).await?;
            let token = match &account.login {
                Some(login) => unwrap_login(crypto, &key, &account.username, login).await.ok(),
                None => None,
            };
            Ok(Opened { account, upgraded, raw, token })
        }
    }
}

/// Reads the account and opens it with its password. A version 1 account
/// gets its own key and a recovery key here (`true`: it must be saved).
async fn open_with_password<C: Crypto>(
    store: &impl DataStore,
    crypto: &C,
    username: &str,
    password: &str,
    iterations: u32,
) -> Result<(Account<C::Key>, bool, C::Key), Error> {
    let username = normalize_username(username).map_err(|_| wrong_password())?;
    let Some(remote) = store.read(&account_path(&username)).await? else { return Err(wrong_password()) };
    let file = parse_account_file(&remote.text, &username)?;
    let Some(kdf) = &file.kdf else {
        return Err(Error::Other(
            tr(
                "Dieses Konto hat kein Passwort. Nimm deinen Passkey.",
                "This account has no password. Use your passkey.",
            )
            .into(),
        ));
    };
    let password_key = crypto.derive_key(password, kdf).await?;
    let wrong = |e: Error| if e == Error::Decryption { wrong_password() } else { e };
    let (raw, keyring, upgrade) = match &file.wrapped_key {
        Some(wrapped) => {
            let raw = unwrap_key(crypto, &password_key, wrapped, PASSWORD_WRAP).await.map_err(wrong)?;
            let keyring = decrypt_keyring(crypto, &crypto.import_key(&raw).await?, &file).await?;
            (raw, keyring, file.recovery.is_none())
        }
        None => {
            let keyring = decrypt_keyring(crypto, &password_key, &file).await.map_err(wrong)?;
            (crypto.random_bytes(32), keyring, true)
        }
    };
    let mut account = Account {
        username,
        key: crypto.import_key(&raw).await?,
        kdf: file.kdf,
        tokens: file.tokens,
        keyring,
        sha: remote.sha,
        // With the same password key, so devices that kept it reach the new account key.
        wrapped_key: Some(match file.wrapped_key {
            Some(wrapped) => wrapped,
            None => wrap_key(crypto, &password_key, &raw, PASSWORD_WRAP).await?,
        }),
        recovery: file.recovery,
        login: file.login,
        passkeys: file.passkeys,
        version: file.format_version,
    };
    if upgrade {
        set_recovery(crypto, &mut account, &raw, iterations).await?;
        if account.keyring.account_id.is_empty() {
            account.keyring.account_id = crypto.random_hex(8);
        }
    }
    Ok((account, upgrade, password_key))
}

/// Writes the account over the version it was read from.
pub(crate) async fn write_account<C: Crypto>(
    store: &impl DataStore,
    crypto: &C,
    account: &mut Account<C::Key>,
    message: &str,
) -> Result<(), Error> {
    let text = account_text_with(crypto, account).await?;
    account.sha = store.write(&account_path(&account.username), &text, Some(&account.sha), message).await?;
    account.version = account.next_version();
    Ok(())
}

/// Opens the account with its password. `token` becomes one of its tokens,
/// e.g. the new one after the old one expired.
pub async fn sign_in<C: Crypto>(
    store: &impl DataStore,
    crypto: &C,
    username: &str,
    password: &str,
    login: impl Into<LoginSecret>,
) -> Result<Account<C::Key>, Error> {
    sign_in_with(store, crypto, username, password, login, crate::crypto::DEFAULT_ITERATIONS).await
}

/// [`sign_in`] with the PBKDF2 rounds for an account brought to the current version.
pub async fn sign_in_with<C: Crypto>(
    store: &impl DataStore,
    crypto: &C,
    username: &str,
    password: &str,
    login: impl Into<LoginSecret>,
    iterations: u32,
) -> Result<Account<C::Key>, Error> {
    let login = login.into();
    let (mut account, upgraded, password_key) =
        open_with_password(store, crypto, username, password, iterations).await?;
    let fingerprint = token_fingerprint(crypto, &login.token).await?;
    let new_token = !account.tokens.contains(&fingerprint);
    if new_token {
        account.tokens.push(fingerprint);
        rewrite_logins(crypto, &mut account, |secret| secret.login = login.clone()).await?;
    }
    // A new token (the old one expired) goes into the login; so does the first
    // one once the password is strong enough, and a name to one without.
    let unnamed = account.login.as_ref().is_none_or(|l| !l.is_published());
    let new_login = (new_token || unnamed) && new_password_problem(password, &account.username).is_none();
    if new_login {
        let secret = match (&account.login, new_token) {
            (Some(old), false) => unwrap_login(crypto, &password_key, &account.username, old).await.unwrap_or(login),
            _ => login,
        };
        let made = make_login(crypto, &password_key, &account.username, password, &secret, iterations).await?;
        account.login = Some(made);
    }
    if upgraded {
        let message = format!("Konto {} mit Wiederherstellungsschlüssel", account.username);
        write_account(store, crypto, &mut account, &message).await?;
    } else if new_token || new_login {
        save_account(store, crypto, &mut account, |_| {}).await?;
    }
    Ok(account)
}

/// Opens the file with a key a device kept: the account's key, or (from
/// before the account had one) the password's, which opens the account's key.
/// The key to keep from now on comes back in the account.
async fn open_with_key<C: Crypto>(crypto: &C, file: &AccountFile, key: C::Key) -> Result<(C::Key, Keyring), Error> {
    match decrypt_keyring(crypto, &key, file).await {
        Ok(keyring) => Ok((key, keyring)),
        Err(Error::Decryption) if file.wrapped_key.is_some() => {
            let wrapped = file.wrapped_key.as_ref().expect("checked");
            let raw = unwrap_key(crypto, &key, wrapped, PASSWORD_WRAP).await?;
            let key = crypto.import_key(&raw).await?;
            let keyring = decrypt_keyring(crypto, &key, file).await?;
            Ok((key, keyring))
        }
        Err(error) => Err(error),
    }
}

/// Reads the account with the key a device kept. None if there is no account
/// of that name (any more: maybe it has a new username). `Error::Decryption`
/// if the key no longer opens it.
pub async fn load_account<C: Crypto>(
    store: &impl DataStore,
    crypto: &C,
    username: &str,
    key: C::Key,
) -> Result<Option<Account<C::Key>>, Error> {
    let Some(remote) = store.read(&account_path(username)).await? else { return Ok(None) };
    let file = parse_account_file(&remote.text, username)?;
    let (key, keyring) = open_with_key(crypto, &file, key).await?;
    Ok(Some(Account {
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
    }))
}

/// Applies `change` to the keyring and saves it. If another device saved in
/// the meantime, both keyrings are merged and `change` is applied again.
pub async fn save_account<C: Crypto>(
    store: &impl DataStore,
    crypto: &C,
    account: &mut Account<C::Key>,
    change: impl Fn(&mut Keyring),
) -> Result<(), Error> {
    let path = account_path(&account.username);
    let message = format!("Konto {} aktualisiert", account.username);
    for _ in 0..5 {
        change(&mut account.keyring);
        let text = account_text_with(crypto, account).await?;
        match store.write(&path, &text, Some(&account.sha), &message).await {
            Ok(sha) => {
                account.sha = sha;
                account.version = account.next_version();
                return Ok(());
            }
            Err(Error::Conflict) => {
                let Some(remote) = store.read(&path).await? else {
                    return Err(Error::Other(trf!(
                        "Das Konto «{}» gibt es nicht mehr.",
                        "The account “{}” no longer exists.",
                        account.username
                    )));
                };
                let file = parse_account_file(&remote.text, &account.username)?;
                // A new password elsewhere keeps the account's key; the file says how to reach it now.
                let (key, theirs) = open_with_key(crypto, &file, account.key.clone()).await?;
                account.key = key;
                account.keyring = merge_keyrings(&theirs, &account.keyring);
                account.kdf = file.kdf;
                account.wrapped_key = file.wrapped_key;
                account.recovery = file.recovery;
                account.login = file.login;
                account.passkeys = file.passkeys;
                account.version = file.format_version;
                for token in file.tokens {
                    if !account.tokens.contains(&token) {
                        account.tokens.push(token);
                    }
                }
                account.sha = remote.sha;
            }
            Err(error) => return Err(error),
        }
    }
    Err(Error::Conflict)
}

// Settings that need the password. Each reads the newest version of the file
// first, so nothing another device saved is lost; a conflict is tried again.

pub(crate) const ATTEMPTS: usize = 3;

/// The recovery key, after checking the proof.
pub async fn show_recovery_key<C: Crypto>(
    store: &impl DataStore,
    crypto: &C,
    username: &str,
    proof: impl Into<Proof<'_>>,
    iterations: u32,
) -> Result<Account<C::Key>, Error> {
    let proof = proof.into();
    for _ in 0..ATTEMPTS {
        let Opened { mut account, upgraded, .. } = open_with(store, crypto, username, proof, iterations).await?;
        if upgraded {
            let message = format!("Konto {} mit Wiederherstellungsschlüssel", account.username);
            match write_account(store, crypto, &mut account, &message).await {
                Err(Error::Conflict) => continue,
                other => other?,
            }
        }
        return Ok(account);
    }
    Err(Error::Conflict)
}

/// Replaces the recovery key: the old one no longer opens the account.
pub async fn renew_recovery_key<C: Crypto>(
    store: &impl DataStore,
    crypto: &C,
    username: &str,
    proof: impl Into<Proof<'_>>,
    iterations: u32,
) -> Result<Account<C::Key>, Error> {
    let proof = proof.into();
    for _ in 0..ATTEMPTS {
        let Opened { mut account, raw, .. } = open_with(store, crypto, username, proof, iterations).await?;
        set_recovery(crypto, &mut account, &raw, iterations).await?;
        let message = format!("Konto {}: neuer Wiederherstellungsschlüssel", account.username);
        match write_account(store, crypto, &mut account, &message).await {
            Err(Error::Conflict) => continue,
            other => other?,
        }
        return Ok(account);
    }
    Err(Error::Conflict)
}

/// A new password for an account that has one. The account's key stays, so the person's other devices
/// stay signed in. The login keeps its token; without one it gets `token`,
/// this device's.
pub async fn change_password<C: Crypto>(
    store: &impl DataStore,
    crypto: &C,
    username: &str,
    proof: impl Into<Proof<'_>>,
    new_password: &str,
    token: impl Into<LoginSecret>,
    iterations: u32,
) -> Result<Account<C::Key>, Error> {
    let token = token.into();
    let proof = proof.into();
    for _ in 0..ATTEMPTS {
        let Opened { mut account, raw, token: kept, .. } =
            open_with(store, crypto, username, proof, iterations).await?;
        if !account.has_password() {
            return Err(no_password_anymore());
        }
        new_password_ok(new_password, &account.username)?;
        let login = kept.unwrap_or_else(|| token.clone());
        set_password(crypto, &mut account, &raw, new_password, iterations, Some(&login)).await?;
        let message = format!("Konto {}: neues Passwort", account.username);
        match write_account(store, crypto, &mut account, &message).await {
            Err(Error::Conflict) => continue,
            other => other?,
        }
        return Ok(account);
    }
    Err(Error::Conflict)
}

/// Reads the account and opens it with its recovery key.
async fn open_with_recovery<C: Crypto>(
    store: &impl DataStore,
    crypto: &C,
    username: &str,
    recovery_key: &str,
) -> Result<Opened<C::Key>, Error> {
    let wrong = || {
        Error::Other(
            tr("Benutzername oder Wiederherstellungsschlüssel stimmt nicht.", "Wrong username or recovery key.").into(),
        )
    };
    let username = normalize_username(username).map_err(|_| wrong())?;
    let Some(remote) = store.read(&account_path(&username)).await? else { return Err(wrong()) };
    let file = parse_account_file(&remote.text, &username)?;
    let Some(recovery) = &file.recovery else { return Err(wrong()) };
    let recovery_key_key = crypto.derive_key(&normalize_recovery_key(recovery_key), &recovery.kdf).await?;
    let wrapped = Wrapped { iv: recovery.iv.clone(), data: recovery.data.clone() };
    let raw = unwrap_key(crypto, &recovery_key_key, &wrapped, RECOVERY_WRAP)
        .await
        .map_err(|e| if e == Error::Decryption { wrong() } else { e })?;
    let key = crypto.import_key(&raw).await?;
    let keyring = decrypt_keyring(crypto, &key, &file).await?;
    let account = Account {
        username,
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
    Ok(Opened { account, upgraded: false, raw, token: None })
}

/// `login`'s token becomes one of the account's, in every passkey's login too.
async fn take_token<C: Crypto>(crypto: &C, account: &mut Account<C::Key>, login: &LoginSecret) -> Result<(), Error> {
    rewrite_logins(crypto, account, |secret| secret.login = login.clone()).await?;
    let fingerprint = token_fingerprint(crypto, &login.token).await?;
    if !account.tokens.contains(&fingerprint) {
        account.tokens.push(fingerprint);
    }
    Ok(())
}

/// Checks the recovery key before the browser makes a passkey: gives the
/// account's id and the ids of its passkeys, which that takes.
pub async fn check_recovery_key(
    store: &impl DataStore,
    crypto: &impl Crypto,
    username: &str,
    recovery_key: &str,
) -> Result<(String, Vec<String>), Error> {
    let keyring = open_with_recovery(store, crypto, username, recovery_key).await?.account.keyring;
    Ok((keyring.account_id, keyring.passkeys.into_iter().map(|p| p.credential).collect()))
}

/// Opens the account with the recovery key and gives it a new passkey, after
/// the others were lost. A password goes: it was forgotten.
pub async fn recover_with_passkey<C: Crypto>(
    store: &impl DataStore,
    crypto: &C,
    username: &str,
    recovery_key: &str,
    passkey: &NewPasskey,
    login: impl Into<LoginSecret>,
) -> Result<Account<C::Key>, Error> {
    let login = login.into();
    for _ in 0..ATTEMPTS {
        let Opened { mut account, raw, .. } = open_with_recovery(store, crypto, username, recovery_key).await?;
        account.kdf = None;
        account.wrapped_key = None;
        account.login = None;
        take_token(crypto, &mut account, &login).await?;
        put_passkey(crypto, &mut account, &raw, passkey, login.clone()).await?;
        let message = format!("Konto {}: neuer Passkey mit Wiederherstellungsschlüssel", account.username);
        match write_account(store, crypto, &mut account, &message).await {
            Err(Error::Conflict) => continue,
            other => other?,
        }
        return Ok(account);
    }
    Err(Error::Conflict)
}

fn no_password_anymore() -> Error {
    Error::Other(
        tr(
            "Dieses Konto hat kein Passwort und bekommt auch keines mehr. Nimm einen Passkey.",
            "This account has no password and cannot get one again. Use a passkey.",
        )
        .into(),
    )
}

/// Opens an account that has a password with the recovery key and sets a new
/// one, for browsers without passkeys. `token` becomes one of its tokens.
pub async fn recover_account<C: Crypto>(
    store: &impl DataStore,
    crypto: &C,
    username: &str,
    recovery_key: &str,
    new_password: &str,
    login: impl Into<LoginSecret>,
    iterations: u32,
) -> Result<Account<C::Key>, Error> {
    let login = login.into();
    new_password_ok(new_password, username)?;
    for _ in 0..ATTEMPTS {
        let Opened { mut account, raw, .. } = open_with_recovery(store, crypto, username, recovery_key).await?;
        if !account.has_password() {
            return Err(no_password_anymore());
        }
        // The old login needs the forgotten password: this device's token replaces it.
        set_password(crypto, &mut account, &raw, new_password, iterations, Some(&login)).await?;
        take_token(crypto, &mut account, &login).await?;
        let message = format!("Konto {}: Passwort mit Wiederherstellungsschlüssel neu gesetzt", account.username);
        match write_account(store, crypto, &mut account, &message).await {
            Err(Error::Conflict) => continue,
            other => other?,
        }
        return Ok(account);
    }
    Err(Error::Conflict)
}

/// Gives the account a new username: the file moves to `users/<new>.json`.
/// Admin accounts keep theirs, since the code knows them by name.
pub async fn change_username<C: Crypto>(
    store: &impl DataStore,
    crypto: &C,
    username: &str,
    proof: impl Into<Proof<'_>>,
    new_username: &str,
    iterations: u32,
) -> Result<Account<C::Key>, Error> {
    let new_username = normalize_username(new_username)?;
    if is_admin(username) {
        return Err(Error::Other(
            tr("Ein Admin-Konto behält seinen Benutzernamen.", "An admin account keeps its username.").into(),
        ));
    }
    if is_admin(&new_username) {
        return Err(Error::Other(tr("Diesen Benutzernamen gibt es schon.", "This username is already taken.").into()));
    }
    let proof = proof.into();
    let Opened { mut account, token, .. } = open_with(store, crypto, username, proof, iterations).await?;
    if account.username == new_username {
        return Ok(account);
    }
    let (old_name, old_sha) = (account.username.clone(), account.sha.clone());
    account.username = new_username;
    // The password's login names its account: it moves along, which takes the password.
    account.login = match (proof, token, &account.kdf) {
        (Proof::Password(password), Some(secret), Some(kdf)) => {
            let key = crypto.derive_key(password, kdf).await?;
            Some(make_login(crypto, &key, &account.username, password, &secret, iterations).await?)
        }
        (Proof::Passkey(_), _, Some(_)) => {
            return Err(Error::Other(tr("Dafür braucht es dein Passwort.", "This needs your password.").into()));
        }
        _ => None,
    };
    let name = account.username.clone();
    rewrite_logins(crypto, &mut account, |secret| secret.username = name.clone()).await?;
    let text = account_text_with(crypto, &account).await?;
    let message = format!("Konto {old_name} heisst jetzt {}", account.username);
    account.sha = match store.write(&account_path(&account.username), &text, None, &message).await {
        Ok(sha) => sha,
        Err(Error::Conflict) => {
            return Err(Error::Other(
                tr("Diesen Benutzernamen gibt es schon.", "This username is already taken.").into(),
            ));
        }
        Err(error) => return Err(error),
    };
    if let Err(error) = store.remove(&account_path(&old_name), &old_sha, &message).await {
        // Changed elsewhere meanwhile: keep the old file rather than lose that change; undo the new one.
        let _ = store.remove(&account_path(&account.username), &account.sha, "Umbenennen abgebrochen").await;
        return Err(error);
    }
    Ok(account)
}

/// Takes the password out of the account, for good: from then on only passkeys and the
/// recovery key open it. `passkey` shows that one works. The app then shows
/// the recovery key (in the account's keyring): without a password it is the
/// only way back once the passkeys are gone.
///
/// Older versions of the file stay in the repository's history and still open
/// with the old password.
pub async fn remove_password<C: Crypto>(
    store: &impl DataStore,
    crypto: &C,
    username: &str,
    passkey: &PasskeyKeys,
) -> Result<Account<C::Key>, Error> {
    for _ in 0..ATTEMPTS {
        let Opened { mut account, .. } = open_with_passkey(store, crypto, username, passkey).await?;
        if account.recovery.is_none() || account.keyring.recovery_key.is_empty() {
            return Err(Error::Other(
                tr("Dein Konto hat noch keinen Wiederherstellungsschlüssel.", "Your account has no recovery key yet.")
                    .into(),
            ));
        }
        account.kdf = None;
        account.wrapped_key = None;
        account.login = None;
        let message = format!("Konto {}: Passwort entfernt", account.username);
        match write_account(store, crypto, &mut account, &message).await {
            Err(Error::Conflict) => continue,
            other => other?,
        }
        return Ok(account);
    }
    Err(Error::Conflict)
}

/// The error of [`enable_login`] for the right password when it is too weak.
pub fn weak_password() -> &'static str {
    tr(
        "Dein Passwort ist zu leicht zu erraten. Wähl ein neues.",
        "Your password is too easy to guess. Choose a new one.",
    )
}

/// Gives an account without login one, with `token` (this device's), so new
/// browsers can sign in with username and password. Fails if the password is
/// too weak to be published: then a new password brings the login.
pub async fn enable_login<C: Crypto>(
    store: &impl DataStore,
    crypto: &C,
    username: &str,
    password: &str,
    token: impl Into<LoginSecret>,
    iterations: u32,
) -> Result<Account<C::Key>, Error> {
    let token = token.into();
    for _ in 0..ATTEMPTS {
        let (mut account, _, password_key) = open_with_password(store, crypto, username, password, iterations).await?;
        if account.login.as_ref().is_some_and(Login::is_published) {
            return Ok(account);
        }
        if new_password_problem(password, &account.username).is_some() {
            return Err(Error::Other(weak_password().into()));
        }
        // A login of the first days keeps its token and gets a name.
        let secret = match &account.login {
            Some(old) => unwrap_login(crypto, &password_key, &account.username, old).await.unwrap_or(token.clone()),
            None => token.clone(),
        };
        let made = make_login(crypto, &password_key, &account.username, password, &secret, iterations).await?;
        account.login = Some(made);
        let message = format!("Konto {} aktualisiert", account.username);
        match write_account(store, crypto, &mut account, &message).await {
            Err(Error::Conflict) => continue,
            other => other?,
        }
        return Ok(account);
    }
    Err(Error::Conflict)
}

/// A keyring entry for a space, from its raw key.
pub fn keyring_entry(app: &str, id: &str, raw_key: &[u8], salt: &str, name: &str, now: &str) -> KeyringEntry {
    KeyringEntry {
        app: app.to_owned(),
        id: id.to_owned(),
        key: bytes_to_base64(raw_key),
        salt: salt.to_owned(),
        name: name.to_owned(),
        updated_at: now.to_owned(),
        removed: false,
    }
}

/// The key of a keyring entry, ready to use.
pub async fn entry_key<C: Crypto>(crypto: &C, entry: &KeyringEntry) -> Result<C::Key, Error> {
    crypto.import_key(&base64_to_bytes(&entry.key).ok_or(Error::Decryption)?).await
}
