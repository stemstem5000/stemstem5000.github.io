//! A person's account: a username, a password and a keyring with the key
//! of every space the person belongs to, in every app. One file per person
//! in the data repository (`users/<name>.json`); the keyring is encrypted with
//! a key derived from the password, so nobody else can read it, not even the admin.
//!
//! The admin gives each person their own token. The file keeps a fingerprint
//! of each token that belongs to the account (SHA-256, not the token), so a
//! device that opens the person's link again finds the account and only asks
//! for the password. The token itself is never stored in the account.

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::Error;
use crate::crypto::{Crypto, KdfParams, decrypt_text, encrypt_text, new_kdf_params};
use crate::encoding::{base64_to_bytes, bytes_to_base64, hex, is_base64};
use crate::space::Cipher;
use crate::store::DataStore;
use crate::validation::is_hex_id;

pub const ACCOUNTS_DIR: &str = "users";
pub const ACCOUNT_FORMAT: &str = "spaces-account";
pub const ACCOUNT_FORMAT_VERSION: u32 = 1;
/// Shortest password, in characters.
pub const MIN_PASSWORD: usize = 10;
pub const MIN_USERNAME: usize = 2;
pub const MAX_USERNAME: usize = 30;

/// The accounts that see the admin area. Only who can change this code (the
/// website's repository) decides it. Anyone with a token can still read and
/// remove files through GitHub directly: this keeps the admin pages from the
/// curious and from mistakes, it is no lock.
pub const ADMINS: [&str; 1] = ["stemstem5000"];

/// Whether this account sees the admin area.
pub fn is_admin(username: &str) -> bool {
    ADMINS.contains(&username)
}

/// Lower case, `a-z`, `0-9`, `.`, `_` and `-`, starting with a letter or digit.
pub fn normalize_username(input: &str) -> Result<String, Error> {
    let name = input.trim().to_lowercase();
    let length = name.chars().count();
    if !(MIN_USERNAME..=MAX_USERNAME).contains(&length) {
        return Err(Error::Other(format!("Der Benutzername braucht {MIN_USERNAME} bis {MAX_USERNAME} Zeichen.")));
    }
    let allowed = name.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || matches!(c, '.' | '_' | '-'));
    if !allowed || !name.starts_with(|c: char| c.is_ascii_alphanumeric()) {
        return Err(Error::Other(
            "Der Benutzername darf nur Buchstaben a–z, Ziffern, Punkt, Bindestrich und Unterstrich enthalten.".into(),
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
    pub kdf: KdfParams,
    pub cipher: Cipher,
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
    /// The salt the key was derived with: a new passphrase of the space means a new salt.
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
pub struct Keyring {
    #[serde(default)]
    pub spaces: Vec<KeyringEntry>,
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

/// Both devices' keyrings in one: of two entries for the same space, the newer wins.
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
    merged
}

/// A signed-in account.
#[derive(Clone, Debug)]
pub struct Account<K> {
    pub username: String,
    pub key: K,
    pub kdf: KdfParams,
    pub tokens: Vec<String>,
    pub keyring: Keyring,
    /// sha of the file that was read, to write the next version.
    pub sha: String,
}

/// A token's fingerprint: identifies it without revealing it.
pub async fn token_fingerprint(crypto: &impl Crypto, token: &str) -> Result<String, Error> {
    Ok(hex(&crypto.sha256(format!("spaces-token:{}", token.trim()).as_bytes()).await?))
}

fn context(username: &str) -> String {
    format!("{ACCOUNT_FORMAT}:v{ACCOUNT_FORMAT_VERSION}:{username}")
}

fn invalid_file() -> Error {
    Error::Other("Die Kontodatei ist beschädigt.".into())
}

pub fn parse_account_file(text: &str, username: &str) -> Result<AccountFile, Error> {
    let raw: Value = serde_json::from_str(text).map_err(|_| invalid_file())?;
    let file: AccountFile = serde_json::from_value(raw).map_err(|_| invalid_file())?;
    let valid = file.format == ACCOUNT_FORMAT
        && file.format_version == ACCOUNT_FORMAT_VERSION
        && file.username == username
        && file.tokens.iter().all(|t| t.len() == 64 && t.bytes().all(|b| b.is_ascii_hexdigit()))
        && file.kdf.name == "PBKDF2"
        && file.kdf.hash == "SHA-256"
        && (1000..=10_000_000).contains(&file.kdf.iterations)
        && is_base64(&file.kdf.salt)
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
    });
    if valid { Ok(keyring) } else { Err(invalid_file()) }
}

async fn decrypt_keyring<C: Crypto>(crypto: &C, key: &C::Key, file: &AccountFile) -> Result<Keyring, Error> {
    let text = decrypt_text(crypto, key, &file.cipher.iv, &file.data, &context(&file.username)).await?;
    checked_keyring(serde_json::from_str(&text).map_err(|_| invalid_file())?)
}

async fn account_text<C: Crypto>(crypto: &C, account: &Account<C::Key>) -> Result<String, Error> {
    let plain = serde_json::to_string(&account.keyring).expect("keyrings serialize");
    let encrypted = encrypt_text(crypto, &account.key, &plain, &context(&account.username)).await?;
    let file = AccountFile {
        format: ACCOUNT_FORMAT.into(),
        format_version: ACCOUNT_FORMAT_VERSION,
        username: account.username.clone(),
        tokens: account.tokens.clone(),
        kdf: account.kdf.clone(),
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

fn password_ok(password: &str) -> Result<(), Error> {
    if password.chars().count() < MIN_PASSWORD {
        return Err(Error::Other(format!("Das Passwort braucht mindestens {MIN_PASSWORD} Zeichen.")));
    }
    Ok(())
}

/// A new account for the person `token` was made for. A token that already
/// belongs to an account makes no second one. `iterations` of PBKDF2:
/// [`crate::crypto::DEFAULT_ITERATIONS`] in the apps.
pub async fn create_account<C: Crypto>(
    store: &impl DataStore,
    crypto: &C,
    username: &str,
    password: &str,
    token: &str,
    iterations: u32,
) -> Result<Account<C::Key>, Error> {
    let username = normalize_username(username)?;
    password_ok(password)?;
    if let Some(owner) = find_account(store, crypto, token).await? {
        return Err(Error::Other(format!("Zu diesem Zugang gibt es schon das Konto «{owner}». Melde dich damit an.")));
    }
    let kdf = new_kdf_params(crypto, iterations);
    let mut account = Account {
        key: crypto.derive_key(password, &kdf).await?,
        username,
        kdf,
        tokens: vec![token_fingerprint(crypto, token).await?],
        keyring: Keyring::default(),
        sha: String::new(),
    };
    let text = account_text(crypto, &account).await?;
    let message = format!("Konto {} angelegt", account.username);
    account.sha = match store.write(&account_path(&account.username), &text, None, &message).await {
        Ok(sha) => sha,
        Err(Error::Conflict) => return Err(Error::Other("Diesen Benutzernamen gibt es schon.".into())),
        Err(error) => return Err(error),
    };
    Ok(account)
}

/// Opens the account with its password. `token` becomes one of its tokens,
/// e.g. the new one after the old one expired.
pub async fn sign_in<C: Crypto>(
    store: &impl DataStore,
    crypto: &C,
    username: &str,
    password: &str,
    token: &str,
) -> Result<Account<C::Key>, Error> {
    let wrong = || Error::Other("Benutzername oder Passwort stimmt nicht.".into());
    let username = normalize_username(username).map_err(|_| wrong())?;
    let Some(remote) = store.read(&account_path(&username)).await? else { return Err(wrong()) };
    let file = parse_account_file(&remote.text, &username)?;
    let key = crypto.derive_key(password, &file.kdf).await?;
    let keyring = match decrypt_keyring(crypto, &key, &file).await {
        Err(Error::Decryption) => return Err(wrong()),
        other => other?,
    };
    let mut account = Account { username, key, kdf: file.kdf, tokens: file.tokens, keyring, sha: remote.sha };
    let fingerprint = token_fingerprint(crypto, token).await?;
    if !account.tokens.contains(&fingerprint) {
        account.tokens.push(fingerprint);
        save_account(store, crypto, &mut account, |_| {}).await?;
    }
    Ok(account)
}

/// Reads the account with the key a device kept. `Error::Decryption` if the
/// password was changed elsewhere, `Error::Access`-like errors pass through.
pub async fn load_account<C: Crypto>(
    store: &impl DataStore,
    crypto: &C,
    username: &str,
    key: C::Key,
) -> Result<Account<C::Key>, Error> {
    let Some(remote) = store.read(&account_path(username)).await? else {
        return Err(Error::Other(format!("Das Konto «{username}» gibt es nicht mehr.")));
    };
    let file = parse_account_file(&remote.text, username)?;
    let keyring = decrypt_keyring(crypto, &key, &file).await?;
    Ok(Account { username: username.to_owned(), key, kdf: file.kdf, tokens: file.tokens, keyring, sha: remote.sha })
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
        let text = account_text(crypto, account).await?;
        match store.write(&path, &text, Some(&account.sha), &message).await {
            Ok(sha) => {
                account.sha = sha;
                return Ok(());
            }
            Err(Error::Conflict) => {
                let Some(remote) = store.read(&path).await? else {
                    return Err(Error::Other(format!("Das Konto «{}» gibt es nicht mehr.", account.username)));
                };
                let file = parse_account_file(&remote.text, &account.username)?;
                // A new password elsewhere: this device's key no longer opens it.
                let theirs = decrypt_keyring(crypto, &account.key, &file).await?;
                account.keyring = merge_keyrings(&theirs, &account.keyring);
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
