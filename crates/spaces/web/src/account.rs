//! The account on this device (see `spaces_core::account`). Shared by all
//! apps: signing in once opens every app. The device keeps the username in
//! local storage and the account's key in IndexedDB, as a CryptoKey that can
//! be used but not read out; the password itself is never stored.
//!
//! Only a token from the person's own access link counts for the account
//! (see [`crate::device::load_own_access`]): invitations of earlier versions
//! carried the inviter's token, which must not lead to the inviter's account.

use spaces_core::lang::tr;
use std::cell::RefCell;
use std::rc::Rc;

use spaces_core::Error;
use spaces_core::account::{
    Account, Keyring, LoginSecret, Proof, change_password, change_username, check_recovery_key,
    create_account_with_passkey, enable_login, entry_key, find_account, keyring_entry, list_accounts, load_account,
    login_name, normalize_username, open_published_login, recover_account, recover_with_passkey, remove_password,
    renew_recovery_key, save_account, show_recovery_key, sign_in, token_fingerprint, ways_in,
};
use spaces_core::crypto::{Crypto, DEFAULT_ITERATIONS, KdfParams, PublicJwk};
use spaces_core::device::SpaceList;
use spaces_core::invites::move_person;
use spaces_core::links::AccessGrant;
use spaces_core::passkey::{
    KnownPasskey, NewPasskey, PasskeyKeys, PasskeySecret, add_passkey, find_passkey_account, open_published_passkey,
    passkey_keys, protect_passkeys, remove_passkey, sign_in_with_passkey,
};
use spaces_core::pictures::Picture;
use spaces_core::space::{Member, Space, SpaceDocument, load_space, save_space};
use wasm_bindgen::JsCast;
use web_sys::CryptoKey;

use crate::browser::{load_setting, now_iso, remove_setting, setting_keys, store_setting};
use crate::config::{SpaceApp, app};
use crate::device::{
    StoredKey, access_expiry, clear_own_access, load_own_access, load_seen_revision_of, load_spaces, store_grant,
    store_key, token_expiry,
};
use crate::idb::KeyValueDb;
use crate::passkey;
use crate::store::{Store, fetch_published_login, open_account_store, open_data_store_of, open_ticket_store};
use crate::web_crypto::WebCrypto;

const USER_KEY: &str = "spaces:user";
/// The storage prefixes of the apps used on this device, to sign out of all of them.
const APPS_KEY: &str = "spaces:apps";
const APP_DIRS_KEY: &str = "spaces:app-dirs";

thread_local! {
    /// The account as read from the repository, once per page.
    static CURRENT: RefCell<Option<Account<CryptoKey>>> = const { RefCell::new(None) };
}

fn account_keys() -> KeyValueDb {
    KeyValueDb { name: "spaces-account", store: "keys", key_path: None }
}

/// Who is signed in on this device.
pub fn signed_in_user() -> Option<String> {
    load_setting(USER_KEY).filter(|u| !u.is_empty())
}

/// Notes that `app` is used on this device (see [`sign_out`]), and where it
/// keeps its spaces (see [`noted_apps`]).
pub fn note_app(app: &SpaceApp) {
    let mut apps: Vec<String> = load_setting(APPS_KEY).and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default();
    if !apps.iter().any(|a| a == app.storage_prefix) {
        apps.push(app.storage_prefix.to_owned());
        store_setting(APPS_KEY, &serde_json::to_string(&apps).unwrap_or_default());
    }
    let mut dirs = noted_apps();
    if !dirs.iter().any(|(prefix, dir)| prefix == app.storage_prefix && dir == app.data_dir) {
        dirs.retain(|(prefix, _)| prefix != app.storage_prefix);
        dirs.push((app.storage_prefix.to_owned(), app.data_dir.to_owned()));
        store_setting(APP_DIRS_KEY, &serde_json::to_string(&dirs).unwrap_or_default());
    }
}

/// The apps used on this device: storage prefix and folder in the data repository.
pub fn noted_apps() -> Vec<(String, String)> {
    load_setting(APP_DIRS_KEY).and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default()
}

fn store() -> Result<Rc<Store>, Error> {
    store_of(app())
}

/// `app` gives the data repository; the hub has no app of its own.
fn store_of(app: &'static SpaceApp) -> Result<Rc<Store>, Error> {
    let token = load_own_access().ok_or(Error::Access)?;
    Ok(open_account_store(app, &token))
}

async fn remember(account: Account<CryptoKey>) -> String {
    let username = account.username.clone();
    store_setting(USER_KEY, &username);
    let _ = account_keys().put(&username, &account.key).await;
    CURRENT.with(|c| *c.borrow_mut() = Some(account));
    username
}

/// The account this device's own token belongs to; None if it has none yet.
pub async fn token_owner() -> Result<Option<String>, Error> {
    let token = load_own_access().ok_or(Error::Access)?;
    find_account(&*store()?, &WebCrypto, &token).await
}

/// Whether an account has a password, and whether it has passkeys.
pub async fn ways_of(username: &str) -> Result<(bool, bool), Error> {
    ways_in(&*store()?, username).await
}

/// This device's own token and its expiry, for the account's login.
fn own_login() -> Result<LoginSecret, Error> {
    let token = load_own_access().ok_or(Error::Access)?;
    Ok(LoginSecret { expires: token_expiry(&token), token })
}

/// The usernames that are taken.
pub async fn usernames() -> Result<Vec<String>, Error> {
    list_accounts(&*store()?).await
}

/// Creates the person's account with a passkey and signs this device in. The username and the recovery key.
pub async fn create_with_passkey(username: &str) -> Result<(String, String), Error> {
    let username = normalize_username(username)?;
    let (store, login) = (store()?, own_login()?);
    let account_id = WebCrypto.random_hex(8);
    let created = passkey::create(&account_id, &username, &[]).await?;
    let result = async {
        let new = new_passkey(&created, passkey::device_name()).await?;
        create_account_with_passkey(&*store, &WebCrypto, &username, &account_id, &new, login, DEFAULT_ITERATIONS).await
    };
    match result.await {
        Ok(account) => {
            let key = account.keyring.recovery_key.clone();
            Ok((remember(account).await, key))
        }
        Err(error) => {
            passkey::forget(&created.credential).await;
            Err(error)
        }
    }
}

async fn new_passkey(created: &passkey::Created, label: &str) -> Result<NewPasskey, Error> {
    Ok(NewPasskey {
        keys: passkey_keys(&WebCrypto, &created.secret).await?,
        credential: created.credential.clone(),
        label: label.to_owned(),
        created_at: now_iso(),
    })
}

/// Signs this device in. The username.
pub async fn sign_in_with(username: &str, password: &str) -> Result<String, Error> {
    let account = sign_in(&*store()?, &WebCrypto, username, password, own_login()?).await?;
    Ok(remember(account).await)
}

/// The token the website publishes for `name` (normalized), encrypted; None if
/// there is no file for this password.
async fn published_secret(name: &str, password: &str) -> Result<Option<LoginSecret>, Error> {
    let file = login_name(&WebCrypto, name, password, DEFAULT_ITERATIONS).await?;
    let Some(text) = fetch_published_login(&file).await? else { return Ok(None) };
    open_published_login(&WebCrypto, name, password, &text).await.map(Some)
}

/// Signs in a browser that has no access link: the account's published login
/// gives the token (see `spaces_core::account`). The username.
pub async fn sign_in_by_name(username: &str, password: &str) -> Result<String, Error> {
    let wrong = || Error::Other(tr("Benutzername oder Passwort stimmt nicht.", "Wrong username or password.").into());
    let name = normalize_username(username).map_err(|_| wrong())?;
    // Without the right password there is no file: the website cannot tell which was wrong.
    let Some(secret) = published_secret(&name, password).await? else {
        return Err(Error::Other(
            tr("Benutzername oder Passwort stimmt nicht. Oder dein Konto ist noch nicht so weit: Ein neues ist es nach \
             ein paar Minuten. Bei einem älteren öffnest du einmal deinen Zugangslink, meldest dich an und \
             bestätigst dort dein Passwort. Hat dein Konto kein Passwort mehr, nimm den Passkey.", "Wrong username or password. Or your account is not ready yet: a new one is after a few minutes. With an older one, open your access link once, sign in and confirm your password there. If your account no longer has a password, use your passkey.")
                .into(),
        ));
    };
    store_grant(&AccessGrant { token: secret.token.clone(), expires: secret.expires.clone(), name: None });
    let result = sign_in_with(&name, password).await;
    match result {
        Ok(user) => Ok(user),
        Err(error) => {
            clear_own_access();
            Err(match error {
                Error::Access => Error::Other(
                    tr("Dein Zugang ist abgelaufen. Bitte den Admin um einen neuen Zugangslink und öffne ihn; danach \
                     geht es wieder mit Benutzername und Passwort.", "Your access has expired. Ask the admin for a new access link and open it; then username and password will work again.")
                        .into(),
                ),
                // Published before a new password: the old one opens the login, not the account.
                other => other,
            })
        }
    }
}

/// What the website publishes for a passkey.
async fn published_passkey_secret(keys: &PasskeyKeys) -> Result<PasskeySecret, Error> {
    let Some(text) = fetch_published_login(&keys.name).await? else {
        return Err(Error::Other(
            tr("Mit diesem Passkey geht die Anmeldung nicht. Ein neuer ist nach ein paar Minuten bereit; vielleicht wurde \
             er auch aus dem Konto entfernt.", "Signing in with this passkey does not work. A new one is ready after a few minutes; it may also have been removed from the account.")
                .into(),
        ));
    };
    open_published_passkey(&WebCrypto, keys, &text).await
}

/// Signs in with a passkey. A browser without access gets it from the
/// published login, like with the password; a new access link opened here
/// becomes the account's. The username.
pub async fn sign_in_by_passkey() -> Result<String, Error> {
    let keys = passkey_keys(&WebCrypto, &passkey::secret(&[]).await?).await?;
    if load_own_access().is_some() {
        let username = find_passkey_account(&*store()?, &keys).await?;
        return finish_passkey_sign_in(&username, &keys).await;
    }
    let secret = published_passkey_secret(&keys).await?;
    store_grant(&AccessGrant { token: secret.login.token.clone(), expires: secret.login.expires.clone(), name: None });
    finish_passkey_sign_in(&secret.username, &keys).await.map_err(|error| {
        clear_own_access();
        match error {
            Error::Access => Error::Other(
                tr("Dein Zugang ist abgelaufen. Bitte den Admin um einen neuen Zugangslink, öffne ihn und melde dich \
                 dort an; danach geht es wieder ohne.", "Your access has expired. Ask the admin for a new access link, open it and sign in there; then it will work without the link again.")
                    .into(),
            ),
            other => other,
        }
    })
}

/// At this sign-in with a passkey it has proven itself, and the password goes.
pub const PROVEN_SIGN_INS: u32 = 3;

/// Whose recovery key this device still has to show: their password just went.
const SAVE_KEY_KEY: &str = "spaces:save-recovery-key";

/// The recovery key to show until the person says it is saved.
pub fn key_to_save() -> Option<String> {
    let user = signed_in_user()?;
    let key = cached_keyring()?.recovery_key;
    (load_setting(SAVE_KEY_KEY)? == user && !key.is_empty()).then_some(key)
}

pub fn key_is_saved() {
    remove_setting(SAVE_KEY_KEY);
}

async fn finish_passkey_sign_in(username: &str, keys: &PasskeyKeys) -> Result<String, Error> {
    let store = store()?;
    let mut account = sign_in_with_passkey(&*store, &WebCrypto, username, keys, own_login()?).await?;
    // Best effort, tried again next time: signing in works without.
    if account.has_password() && account.keyring.passkey_sign_ins + 1 >= PROVEN_SIGN_INS {
        if let Ok(without) = remove_password(&*store, &WebCrypto, username, keys).await {
            store_setting(SAVE_KEY_KEY, username);
            account = without;
        }
    } else if account.has_password() {
        let mut counted = account.clone();
        if save_account(&*store, &WebCrypto, &mut counted, |k| k.passkey_sign_ins += 1).await.is_ok() {
            account = counted;
        }
    }
    Ok(remember(account).await)
}

/// A recovery key that was checked, and what a new passkey for the account needs.
#[derive(Clone)]
pub struct Recovery {
    username: String,
    recovery_key: String,
    account_id: String,
}

/// Before [`recover_by_passkey`], which has to follow a tap of its own.
pub async fn check_recovery(username: &str, recovery_key: &str) -> Result<Recovery, Error> {
    let account_id = check_recovery_key(&*store()?, &WebCrypto, username, recovery_key).await?;
    Ok(Recovery { username: normalize_username(username)?, recovery_key: recovery_key.to_owned(), account_id })
}

/// Signs this device in with the recovery key and a new passkey. The username.
/// One of the account's passkeys may still be in the password manager without
/// opening the account anymore (its secret changed), so none is excluded: the
/// new one takes its place there.
pub async fn recover_by_passkey(recovery: &Recovery) -> Result<String, Error> {
    let (store, login) = (store()?, own_login()?);
    let Recovery { username, recovery_key, account_id } = recovery;
    let created = passkey::create(account_id, username, &[]).await?;
    let result = async {
        let new = new_passkey(&created, passkey::device_name()).await?;
        recover_with_passkey(&*store, &WebCrypto, username, recovery_key, &new, login).await
    };
    match result.await {
        Ok(account) => Ok(remember(account).await),
        Err(error) => {
            passkey::forget(&created.credential).await;
            Err(error)
        }
    }
}

/// Signs this device in with the recovery key and sets a new password, for
/// an account that has one. The username.
pub async fn recover_with(username: &str, recovery_key: &str, new_password: &str) -> Result<String, Error> {
    let store = store()?;
    let account =
        recover_account(&*store, &WebCrypto, username, recovery_key, new_password, own_login()?, DEFAULT_ITERATIONS)
            .await?;
    Ok(remember(account).await)
}

/// What to do about this device's access.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum AccessState {
    /// It has an end: the day and the days left.
    Expires(String, i64),
    /// The repository no longer takes it.
    Refused,
    /// A new access link was opened, but the account does not know it yet.
    NotInAccount,
}

/// None if there is nothing to say: the access has no end and works, or
/// nobody is signed in.
pub async fn access_state() -> Option<AccessState> {
    signed_in_user()?;
    let token = load_own_access()?;
    match current().await {
        Err(Error::Access) => return Some(AccessState::Refused),
        Ok(Some(account)) => {
            let fingerprint = token_fingerprint(&WebCrypto, &token).await.ok()?;
            if !account.tokens.contains(&fingerprint) {
                return Some(AccessState::NotInAccount);
            }
        }
        _ => {}
    }
    let today: String = now_iso().chars().take(10).collect();
    access_expiry(&today).map(|(day, days)| AccessState::Expires(day, days))
}

/// Where a new access comes from.
#[derive(Clone, Debug)]
pub enum NewAccess {
    /// A link just entered.
    Link(AccessGrant),
    /// A link opened on this device: its token is in use already.
    OnDevice,
    /// The account: another device has taken it over before.
    FromAccount,
}

/// Uses the person's new access on this device and takes it into the account,
/// so other devices get it with password or passkey alone. If that fails, the device
/// keeps the access it had.
pub async fn renew_access(new: NewAccess, confirmed: &Confirmed) -> Result<(), Error> {
    let username = signed_in_or_fail()?;
    let before = load_own_access();
    let from_account = matches!(new, NewAccess::FromAccount);
    let none_yet = || {
        Error::Other(
            tr(
                "In deinem Konto ist noch kein neuer Zugang. Bitte den Admin um einen neuen Zugangslink.",
                "There is no new access in your account yet. Ask the admin for a new access link.",
            )
            .into(),
        )
    };
    let grant = match new {
        NewAccess::Link(grant) => Some(AccessGrant { name: None, ..grant }),
        NewAccess::OnDevice => None,
        NewAccess::FromAccount => {
            let secret = match confirmed {
                Confirmed::Password(password) => published_secret(&username, password).await?.ok_or_else(|| {
                    Error::Other(
                        tr("Das Passwort stimmt nicht. Hast du den neuen Zugang gerade erst auf einem anderen Gerät \
                         übernommen, versuch es in ein paar Minuten noch einmal.", "Wrong password. If you have only just added the new access on another device, try again in a few minutes.")
                            .into(),
                    )
                })?,
                Confirmed::Passkey(keys) => published_passkey_secret(keys).await?.login,
            };
            if before.as_deref().map(str::trim) == Some(secret.token.trim()) {
                return Err(none_yet());
            }
            Some(AccessGrant { token: secret.token.clone(), expires: secret.expires.clone(), name: None })
        }
    };
    // Storing the new one may forget the old one's day.
    let old = before.map(|token| AccessGrant { expires: token_expiry(&token), token, name: None });
    if let Some(grant) = &grant {
        store_grant(grant);
    }
    let signed_in = match confirmed {
        Confirmed::Password(password) => sign_in_with(&username, password).await,
        Confirmed::Passkey(keys) => finish_passkey_sign_in(&username, keys).await,
    };
    match signed_in {
        Ok(_) => Ok(()),
        Err(error) => {
            if let (Some(_), Some(old)) = (&grant, &old) {
                store_grant(old);
            }
            Err(if from_account && matches!(error, Error::Access) { none_yet() } else { error })
        }
    }
}

/// Whether new browsers can sign in to this account, with a passkey or by name (None if unknown, e.g. offline).
pub async fn has_login(app: &'static SpaceApp) -> Option<bool> {
    let account = current_in(app).await.ok()??;
    Some(!account.passkeys.is_empty() || account.login.as_ref().is_some_and(spaces_core::account::Login::is_published))
}

/// What opens the account.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Ways {
    pub password: bool,
    /// Oldest first.
    pub passkeys: Vec<KnownPasskey>,
}

/// None if unknown, e.g. offline.
pub async fn ways(app: &'static SpaceApp) -> Option<Ways> {
    let account = current_in(app).await.ok()??;
    let password = account.has_password();
    Some(Ways { password, passkeys: account.keyring.passkeys })
}

/// How the person showed that it is them.
#[derive(Clone)]
pub enum Confirmed {
    Password(String),
    Passkey(PasskeyKeys),
}

impl Confirmed {
    fn proof(&self) -> Proof<'_> {
        match self {
            Self::Password(password) => Proof::Password(password),
            Self::Passkey(keys) => Proof::Passkey(keys),
        }
    }

    /// With the password, or without one by asking for a passkey of the account.
    pub async fn with(password: Option<String>) -> Result<Self, Error> {
        if let Some(password) = password {
            return Ok(Self::Password(password));
        }
        let known = cached_keyring().map(|k| k.passkeys).unwrap_or_default();
        let ids: Vec<String> = known.into_iter().map(|p| p.credential).collect();
        Ok(Self::Passkey(passkey_keys(&WebCrypto, &passkey::secret(&ids).await?).await?))
    }
}

/// Lets new browsers sign in to this account with username and password.
pub async fn turn_on_login(app: &'static SpaceApp, password: &str) -> Result<(), Error> {
    let username = signed_in_or_fail()?;
    let account =
        enable_login(&*store_of(app)?, &WebCrypto, &username, password, own_login()?, DEFAULT_ITERATIONS).await?;
    remember(account).await;
    Ok(())
}

// Settings. Each needs the password or a passkey and works on the newest
// version of the account; `app` gives the data repository.

fn signed_in_or_fail() -> Result<String, Error> {
    signed_in_user().ok_or_else(|| {
        Error::Other(tr("Auf diesem Gerät ist niemand angemeldet.", "Nobody is signed in on this device.").into())
    })
}

/// The recovery key.
pub async fn reveal_recovery_key(app: &'static SpaceApp, confirmed: &Confirmed) -> Result<String, Error> {
    let username = signed_in_or_fail()?;
    let account =
        show_recovery_key(&*store_of(app)?, &WebCrypto, &username, confirmed.proof(), DEFAULT_ITERATIONS).await?;
    let key = account.keyring.recovery_key.clone();
    remember(account).await;
    Ok(key)
}

/// A new recovery key; the old one no longer works.
pub async fn new_recovery_key(app: &'static SpaceApp, confirmed: &Confirmed) -> Result<String, Error> {
    let username = signed_in_or_fail()?;
    let account =
        renew_recovery_key(&*store_of(app)?, &WebCrypto, &username, confirmed.proof(), DEFAULT_ITERATIONS).await?;
    let key = account.keyring.recovery_key.clone();
    remember(account).await;
    Ok(key)
}

/// A new password; the person's other devices stay signed in.
pub async fn set_new_password(app: &'static SpaceApp, confirmed: &Confirmed, new: &str) -> Result<(), Error> {
    let username = signed_in_or_fail()?;
    let login = own_login()?;
    let proof = confirmed.proof();
    let account =
        change_password(&*store_of(app)?, &WebCrypto, &username, proof, new, login, DEFAULT_ITERATIONS).await?;
    remember(account).await;
    Ok(())
}

/// Takes the password out of the account for good, after asking for a passkey.
pub async fn drop_password(app: &'static SpaceApp) -> Result<(), Error> {
    let username = signed_in_or_fail()?;
    let Confirmed::Passkey(keys) = Confirmed::with(None).await? else { return Err(Error::Decryption) };
    let account = remove_password(&*store_of(app)?, &WebCrypto, &username, &keys).await?;
    store_setting(SAVE_KEY_KEY, &username);
    remember(account).await;
    Ok(())
}

/// Checks the password before the browser makes a passkey: one made for a
/// wrong password would stay behind in the password manager.
pub async fn check(app: &'static SpaceApp, confirmed: &Confirmed) -> Result<(), Error> {
    reveal_recovery_key(app, confirmed).await.map(|_| ())
}

/// Makes a passkey in this browser and puts it into the account.
pub async fn create_passkey(app: &'static SpaceApp, confirmed: &Confirmed, label: &str) -> Result<(), Error> {
    let username = signed_in_or_fail()?;
    let login = own_login()?;
    // Without waiting for the repository: Safari wants to be asked right after the tap.
    let (user_id, existing) = match cached_keyring() {
        Some(keyring) if !keyring.account_id.is_empty() => {
            (keyring.account_id, keyring.passkeys.into_iter().map(|p| p.credential).collect::<Vec<_>>())
        }
        _ => {
            return Err(Error::Other(
                tr(
                    "Das Konto ist noch nicht geladen. Versuch es noch einmal.",
                    "The account is not loaded yet. Try again.",
                )
                .into(),
            ));
        }
    };
    let created = passkey::create(&user_id, &username, &existing).await?;
    let result = async {
        let new = new_passkey(&created, label).await?;
        let proof = confirmed.proof();
        add_passkey(&*store_of(app)?, &WebCrypto, &username, proof, &new, login, DEFAULT_ITERATIONS).await
    };
    match result.await {
        Ok(account) => {
            remember(account).await;
            Ok(())
        }
        Err(error) => {
            passkey::forget(&created.credential).await;
            Err(error)
        }
    }
}

/// Takes a passkey out of the account; devices signed in with it stay so.
pub async fn delete_passkey(app: &'static SpaceApp, known: &KnownPasskey) -> Result<(), Error> {
    let gone = || Error::Other(tr("Das Konto gibt es nicht mehr.", "The account no longer exists.").into());
    let account = current_in(app).await?.ok_or_else(gone)?;
    let store = store_of(app)?;
    let changed = remove_passkey(&*store, &WebCrypto, &account.username, account.key, &known.name).await?;
    remember(changed.ok_or_else(gone)?).await;
    passkey::forget(&known.credential).await;
    Ok(())
}

/// A new username. The person's other devices find the account again by their token.
pub async fn set_new_username(app: &'static SpaceApp, confirmed: &Confirmed, new_name: &str) -> Result<String, Error> {
    let username = signed_in_or_fail()?;
    let account =
        change_username(&*store_of(app)?, &WebCrypto, &username, confirmed.proof(), new_name, DEFAULT_ITERATIONS)
            .await?;
    if account.username != username {
        let _ = account_keys().delete(&username).await;
        // Without it the person gets a new key pair, and others are warned once.
        if let Some(token) = load_own_access() {
            let _ = move_person(&*open_ticket_store(app, &token), &username, &account.username).await;
        }
    }
    Ok(remember(account).await)
}

/// The signed-in account, read once per page. None if nobody is signed in,
/// or if the device's key no longer opens it (the password was changed).
pub async fn current() -> Result<Option<Account<CryptoKey>>, Error> {
    current_in(app()).await
}

/// Who may see the admin area on this device.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum AdminCheck {
    NotSignedIn,
    NotAdmin(String),
    Admin(String),
}

/// Whether the account signed in here is an admin. The account is read and
/// opened with the device's key first, so changing the username in local
/// storage is not enough.
pub async fn check_admin(app: &'static SpaceApp) -> Result<AdminCheck, Error> {
    Ok(match current_in(app).await? {
        None => AdminCheck::NotSignedIn,
        Some(account) if spaces_core::account::is_admin(&account.username) => AdminCheck::Admin(account.username),
        Some(account) => AdminCheck::NotAdmin(account.username),
    })
}

pub(crate) async fn current_in(app: &'static SpaceApp) -> Result<Option<Account<CryptoKey>>, Error> {
    if let Some(account) = CURRENT.with(|c| c.borrow().clone()) {
        return Ok(Some(account));
    }
    let Some(username) = signed_in_user() else { return Ok(None) };
    let key = account_keys().get(&username).await.ok().and_then(|k| k.dyn_into::<CryptoKey>().ok());
    let Some(key) = key else {
        // Without IndexedDB, or cleared: the password is asked again.
        remove_setting(USER_KEY);
        return Ok(None);
    };
    let store = store_of(app)?;
    let mut loaded = load_account(&*store, &WebCrypto, &username, key.clone()).await;
    if let Ok(None) = loaded {
        // A new username, chosen on another device: the token still finds the account.
        if let Some(token) = load_own_access()
            && let Some(renamed) = find_account(&*store, &WebCrypto, &token).await?
        {
            loaded = load_account(&*store, &WebCrypto, &renamed, key).await;
        }
    }
    match loaded {
        Ok(Some(mut account)) => {
            if account.keyring.account_id.is_empty() {
                // Accounts of the first version get an id for the spaces' lists of members.
                let id = WebCrypto.random_hex(8);
                let _ = save_account(&*store, &WebCrypto, &mut account, |k| {
                    if k.account_id.is_empty() {
                        k.account_id = id.clone();
                    }
                })
                .await;
            }
            // Best effort: tried again on the next page.
            let _ = protect_passkeys(&*store, &WebCrypto, &mut account).await;
            if account.username != username {
                let _ = account_keys().delete(&username).await;
            }
            // The key may have changed (see `load_account`): keep the current one.
            remember(account.clone()).await;
            Ok(Some(account))
        }
        Ok(None) => {
            remove_setting(USER_KEY);
            let _ = account_keys().delete(&username).await;
            Ok(None)
        }
        Err(Error::Decryption) => {
            remove_setting(USER_KEY);
            let _ = account_keys().delete(&username).await;
            Ok(None)
        }
        Err(error) => Err(error),
    }
}

/// How this account appears in a space's list of members, as last read on this page.
pub fn cached_member() -> Option<Member> {
    CURRENT.with(|c| c.borrow().as_ref().and_then(Account::member))
}

/// The keyring as last read on this page, without asking the repository.
pub fn cached_keyring() -> Option<Keyring> {
    CURRENT.with(|c| c.borrow().as_ref().map(|a| a.keyring.clone()))
}

async fn update(change: impl Fn(&mut Keyring)) -> Result<(), Error> {
    let Some(mut account) = current().await? else { return Ok(()) };
    save_account(&*store()?, &WebCrypto, &mut account, change).await?;
    CURRENT.with(|c| *c.borrow_mut() = Some(account));
    Ok(())
}

/// Notes this person's profile picture in the account; None without one.
pub(crate) async fn keep_picture(picture: Option<Picture>) -> Result<(), Error> {
    let now = now_iso();
    update(move |k| {
        k.picture = picture.clone();
        k.picture_at = now.clone();
    })
    .await
}

/// The key of a space from a passphrase, and its raw bytes for the keyring.
pub async fn derive_space_key(passphrase: &str, kdf: &KdfParams) -> Result<(CryptoKey, Vec<u8>), Error> {
    let raw = WebCrypto.derive_bits(passphrase, kdf).await?;
    Ok((WebCrypto.import_key(&raw).await?, raw))
}

/// Puts a space of this app into the account (best effort: it is asked again otherwise).
pub async fn add_space(id: &str, raw_key: &[u8], salt: &str, name: &str) -> Result<(), Error> {
    let entry = keyring_entry(app().data_dir, id, raw_key, salt, name, &now_iso());
    update(move |k| k.put(entry.clone())).await
}

/// Puts a space someone invited this person to into the account, and remembers who that was.
pub async fn accept_space(
    data_dir: &str,
    id: &str,
    raw_key: &[u8],
    salt: &str,
    name: &str,
    from: &str,
    sender: &PublicJwk,
) -> Result<(), Error> {
    let now = now_iso();
    let entry = keyring_entry(data_dir, id, raw_key, salt, name, &now);
    update(move |k| {
        k.put(entry.clone());
        k.remember_person(from, sender, &now);
    })
    .await
}

/// Remembers the public key of someone this person invited.
pub async fn remember_person(name: &str, key: &PublicJwk) -> Result<(), Error> {
    if cached_keyring().is_some_and(|k| k.people.iter().any(|p| p.name == name && p.key == *key)) {
        return Ok(());
    }
    let now = now_iso();
    update(move |k| k.remember_person(name, key, &now)).await
}

/// Reads the account again, e.g. for a key another device just put there.
pub async fn reload() -> Result<(), Error> {
    let before = CURRENT.with(|c| c.borrow_mut().take());
    let result = current().await;
    if result.is_err() {
        CURRENT.with(|c| *c.borrow_mut() = before);
    }
    result.map(|_| ())
}

/// Takes a space of this app out of the account, on every device of the person.
pub async fn remove_space(id: &str) -> Result<(), Error> {
    let now = now_iso();
    update(move |k| k.remove(app().data_dir, id, &now)).await
}

/// Keeps the account's name of a space up to date (for the overview of all apps).
pub async fn rename_space(id: &str, name: &str) -> Result<(), Error> {
    let changed = cached_keyring().and_then(|k| k.get(app().data_dir, id).map(|e| e.name != name));
    if changed == Some(true) {
        let now = now_iso();
        update(move |k| {
            k.rename(app().data_dir, id, name, &now);
        })
        .await?;
    }
    Ok(())
}

/// Whether the account holds this space (None if that is unknown, e.g. offline).
pub async fn holds_space(id: &str) -> Option<bool> {
    let account = current().await.ok()??;
    Some(account.keyring.get(app().data_dir, id).is_some())
}

/// The key of a space from the account, stored on this device for next time.
pub async fn key_from_account(id: &str) -> Option<StoredKey> {
    let account = current().await.ok()??;
    let entry = account.keyring.get(app().data_dir, id)?;
    let key = entry_key(&WebCrypto, entry).await.ok()?;
    store_key(id, &entry.salt, &key).await;
    Some(StoredKey { salt: entry.salt.clone(), key })
}

/// The spaces of this app in the account: (id, name).
pub async fn account_spaces() -> Result<Vec<(String, String)>, Error> {
    let Some(account) = current().await? else { return Ok(Vec::new()) };
    Ok(account.keyring.spaces_of(app().data_dir).map(|e| (e.id.clone(), e.name.clone())).collect())
}

/// A space of another app, as it was read.
pub struct ForeignSpace<D> {
    pub id: String,
    pub name: String,
    /// Who is in it; empty if it could not be read.
    pub members: Vec<Member>,
    pub content: Result<D, Error>,
}

/// Reads the account's spaces of another app (or only the one with the id
/// `only`), e.g. the meal plan for the shopping list. Nothing is written or
/// kept on the device. Needs a connection.
pub async fn read_spaces_of<D: SpaceDocument>(
    other: &'static SpaceApp,
    only: Option<&str>,
) -> Result<Vec<ForeignSpace<D>>, Error> {
    // Its key may have changed, or the space may be new, since this page was opened.
    reload().await?;
    let (Some(account), Some(token)) = (current().await?, load_own_access()) else {
        return Err(Error::Other(tr("Dafür musst du angemeldet sein.", "You need to be signed in for this.").into()));
    };
    let store = open_data_store_of(other, &token);
    let entries = account.keyring.spaces_of(other.data_dir).filter(|e| only.is_none_or(|id| e.id == id));
    let reads = entries.map(|entry| {
        let store = store.clone();
        async move {
            let read = async {
                let space = Space { id: entry.id.clone(), key: entry_key(&WebCrypto, entry).await? };
                let seen = load_seen_revision_of(other, &entry.id, &entry.salt);
                load_space::<_, D>(&*store, &WebCrypto, &space, seen).await?.ok_or(Error::MissingSpace)
            };
            let (name, members, content) = match read.await {
                Ok(synced) if !synced.name.is_empty() => (synced.name, synced.members, Ok(synced.document)),
                Ok(synced) => (entry.name.clone(), synced.members, Ok(synced.document)),
                Err(error) => (entry.name.clone(), vec![], Err(error)),
            };
            ForeignSpace { id: entry.id.clone(), name, members, content }
        }
    });
    Ok(futures_util::future::join_all(reads).await)
}

/// Changes a space of another app in the account, e.g. puts ingredients on the
/// shopping list. `change` works on its newest version; what others save at
/// the same moment is merged.
pub async fn change_space_of<D: SpaceDocument>(
    other: &'static SpaceApp,
    id: &str,
    change: impl FnOnce(&mut D),
) -> Result<(), Error> {
    let (Some(account), Some(token)) = (current().await?, load_own_access()) else {
        return Err(Error::Other(tr("Dafür musst du angemeldet sein.", "You need to be signed in for this.").into()));
    };
    let entry = account.keyring.get(other.data_dir, id).ok_or(Error::MissingSpace)?;
    let store = open_data_store_of(other, &token);
    let space = Space { id: entry.id.clone(), key: entry_key(&WebCrypto, entry).await? };
    let seen = load_seen_revision_of(other, &entry.id, &entry.salt);
    let base = load_space::<_, D>(&*store, &WebCrypto, &space, seen).await?.ok_or(Error::MissingSpace)?;
    let mut document = base.document.clone();
    change(&mut document);
    save_space(&*store, &WebCrypto, &space, &base, &base.name, document, None, &now_iso()).await?;
    Ok(())
}

/// Whether this device holds changes, in any app, that were not sent yet: signing out loses them.
pub async fn has_unsent_changes() -> bool {
    if crate::browser::has_unsaved_work() {
        return true;
    }
    let apps: Vec<String> = load_setting(APPS_KEY).and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default();
    for prefix in apps {
        let list = SpaceList::load(load_setting(&format!("{prefix}:spaces")).as_deref(), None);
        for space in list.spaces {
            if crate::offline::has_unsent(&format!("{prefix}:{}", space.id)).await {
                return true;
            }
        }
    }
    false
}

/// Signs this device out of the account and every app: forgets the token,
/// the account's key, and each app's spaces, keys and offline copies.
pub async fn sign_out() {
    if let Some(username) = signed_in_user() {
        let _ = account_keys().delete(&username).await;
    }
    CURRENT.with(|c| *c.borrow_mut() = None);
    let apps: Vec<String> = load_setting(APPS_KEY).and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default();
    for prefix in apps {
        let list_key = format!("{prefix}:spaces");
        let list = SpaceList::load(load_setting(&list_key).as_deref(), None);
        let name: &'static str = Box::leak(prefix.clone().into_boxed_str());
        let keys = KeyValueDb { name, store: "keys", key_path: Some("householdId") };
        let copies = KeyValueDb { name: "spaces-offline", store: "copies", key_path: None };
        for space in list.spaces {
            let _ = keys.delete(&space.id).await;
            let _ = copies.delete(&format!("{prefix}:{}", space.id)).await;
        }
        for key in setting_keys(&format!("{prefix}:")) {
            let per_space =
                key.starts_with(&format!("{prefix}:revision:")) || key.starts_with(&format!("{prefix}:invite-key:"));
            // What an app keeps from the repository for showing it at once (e.g. published recipes).
            let kept = key == format!("{prefix}:public-recipes");
            if key == list_key || per_space || kept || key == format!("{prefix}:access") {
                remove_setting(&key);
            }
        }
    }
    for key in [
        USER_KEY,
        "spaces:access",
        "spaces:token",
        "spaces:token-expiry",
        "spaces:person",
        crate::pictures::OWN_PICTURE_KEY,
    ] {
        remove_setting(key);
    }
    // This app's list is reloaded from storage with the page.
    let _ = load_spaces();
}
