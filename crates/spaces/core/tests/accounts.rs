//! Accounts: username, password and the keyring of a person's spaces.

use spaces_core::account::{
    Keyring, LoginSecret, account_path, change_password, change_username, check_recovery_key, create_account,
    create_account_with_passkey, enable_login, entry_key, find_account, keyring_entry, list_accounts, load_account,
    login_name, merge_keyrings, new_password_problem, normalize_recovery_key, normalize_username, open_published_login,
    parse_account_file, published_login, recover_account, recover_with_passkey, remove_password, renew_recovery_key,
    save_account, show_recovery_key, sign_in, sign_in_with, token_fingerprint, ways_in, weak_password,
};
use spaces_core::app::OWNER;
use spaces_core::crypto::{Crypto, decrypt_text, encrypt_text, new_kdf_params};
use spaces_core::passkey::{
    NewPasskey, PasskeySecret, add_passkey, find_passkey_account, open_published_passkey, passkey_keys,
    protect_passkeys, published_passkey, remove_passkey, sign_in_with_passkey,
};
use spaces_core::testing::{TestCrypto, block_on};
use spaces_core::{DataStore, Error, MemoryStore};

const ID: &str = "0123456789abcdef";
const OTHER: &str = "fedcba9876543210";
const PASSWORD: &str = "vier wörter sind gut";
const NOW: &str = "2026-12-18T10:00:00.000Z";
const LATER: &str = "2026-12-18T11:00:00.000Z";

fn anna(store: &MemoryStore, crypto: &TestCrypto) -> spaces_core::account::Account<[u8; 32]> {
    block_on(create_account(store, crypto, " Anna ", PASSWORD, "github_pat_anna", 1000)).unwrap()
}

fn entry(crypto: &TestCrypto, id: &str, name: &str, now: &str) -> spaces_core::account::KeyringEntry {
    let kdf = new_kdf_params(crypto, 1000);
    let raw = block_on(crypto.derive_bits("passphrase des bereichs", &kdf)).unwrap();
    keyring_entry("budget", id, &raw, &kdf.salt, name, now)
}

#[test]
fn usernames_are_short_plain_and_lower_case() {
    assert_eq!(normalize_username(" Anna.B ").unwrap(), "anna.b");
    assert!(normalize_username("a").is_err());
    assert!(normalize_username("anna b").is_err());
    assert!(normalize_username("-anna").is_err());
    assert!(normalize_username("jörg").is_err());
    assert!(normalize_username(&"a".repeat(31)).is_err());
}

#[test]
fn the_file_shows_neither_token_nor_keys() {
    let (store, crypto) = (MemoryStore::new(), TestCrypto::new());
    let mut account = anna(&store, &crypto);
    let added = entry(&crypto, ID, "Budget 27", NOW);
    block_on(save_account(&store, &crypto, &mut account, |k| k.put(added.clone()))).unwrap();
    let text = block_on(store.read(&account_path("anna"))).unwrap().unwrap().text;
    assert!(text.contains("\"username\": \"anna\""));
    for secret in ["github_pat_anna", PASSWORD, "Budget 27", ID, added.key.as_str()] {
        assert!(!text.contains(secret), "{secret} is readable");
    }
}

#[test]
fn signing_in_opens_the_keyring_on_another_device() {
    let (store, crypto) = (MemoryStore::new(), TestCrypto::new());
    let mut account = anna(&store, &crypto);
    let added = entry(&crypto, ID, "Budget 27", NOW);
    block_on(save_account(&store, &crypto, &mut account, |k| k.put(added.clone()))).unwrap();

    let other = block_on(sign_in(&store, &crypto, "ANNA", PASSWORD, "github_pat_anna")).unwrap();
    let found = other.keyring.get("budget", ID).unwrap();
    assert_eq!(found.name, "Budget 27");
    assert_eq!(block_on(entry_key(&crypto, found)).unwrap().to_vec(), base64(&added.key));
    assert!(other.keyring.get("meals", ID).is_none());
}

fn base64(text: &str) -> Vec<u8> {
    spaces_core::encoding::base64_to_bytes(text).unwrap()
}

#[test]
fn a_wrong_password_or_name_says_the_same() {
    let (store, crypto) = (MemoryStore::new(), TestCrypto::new());
    anna(&store, &crypto);
    let wrong = block_on(sign_in(&store, &crypto, "anna", "falsches passwort", "t")).unwrap_err();
    let unknown = block_on(sign_in(&store, &crypto, "bert", PASSWORD, "t")).unwrap_err();
    assert_eq!(wrong, unknown);
    assert_eq!(wrong.to_string(), "Benutzername oder Passwort stimmt nicht.");
}

#[test]
fn a_username_and_a_token_make_only_one_account() {
    let (store, crypto) = (MemoryStore::new(), TestCrypto::new());
    anna(&store, &crypto);
    let taken = block_on(create_account(&store, &crypto, "anna", PASSWORD, "github_pat_other", 1000)).unwrap_err();
    assert_eq!(taken.to_string(), "Diesen Benutzernamen gibt es schon.");
    let token_used = block_on(create_account(&store, &crypto, "bert", PASSWORD, "github_pat_anna", 1000)).unwrap_err();
    assert!(token_used.to_string().contains("«anna»"));
    let short = block_on(create_account(&store, &crypto, "bert", "kurz", "github_pat_bert", 1000)).unwrap_err();
    assert!(short.to_string().contains("mindestens"));
    assert_eq!(block_on(list_accounts(&store)).unwrap(), ["anna"]);
}

#[test]
fn the_link_finds_its_account_and_a_new_token_joins_it() {
    let (store, crypto) = (MemoryStore::new(), TestCrypto::new());
    anna(&store, &crypto);
    assert_eq!(block_on(find_account(&store, &crypto, " github_pat_anna ")).unwrap().as_deref(), Some("anna"));
    assert_eq!(block_on(find_account(&store, &crypto, "github_pat_neu")).unwrap(), None);

    // The old token expired; the admin sends a new one and Anna signs in with it.
    let account = block_on(sign_in(&store, &crypto, "anna", PASSWORD, "github_pat_neu")).unwrap();
    assert_eq!(account.tokens.len(), 2);
    assert_eq!(block_on(find_account(&store, &crypto, "github_pat_neu")).unwrap().as_deref(), Some("anna"));
    assert_eq!(account.tokens[1], block_on(token_fingerprint(&crypto, "github_pat_neu")).unwrap());
}

#[test]
fn two_devices_adding_spaces_at_once_keep_both() {
    let (store, crypto) = (MemoryStore::new(), TestCrypto::new());
    let mut phone = anna(&store, &crypto);
    let mut laptop = block_on(sign_in(&store, &crypto, "anna", PASSWORD, "github_pat_anna")).unwrap();
    let (a, b) = (entry(&crypto, ID, "A", NOW), entry(&crypto, OTHER, "B", NOW));
    block_on(save_account(&store, &crypto, &mut phone, |k| k.put(a.clone()))).unwrap();
    block_on(save_account(&store, &crypto, &mut laptop, |k| k.put(b.clone()))).unwrap();
    let reloaded = block_on(load_account(&store, &crypto, "anna", laptop.key)).unwrap().unwrap();
    assert!(reloaded.keyring.get("budget", ID).is_some() && reloaded.keyring.get("budget", OTHER).is_some());
}

#[test]
fn a_removed_space_does_not_come_back_from_an_older_copy() {
    let (store, crypto) = (MemoryStore::new(), TestCrypto::new());
    let mut phone = anna(&store, &crypto);
    let a = entry(&crypto, ID, "A", NOW);
    block_on(save_account(&store, &crypto, &mut phone, |k| k.put(a.clone()))).unwrap();
    let mut laptop = block_on(sign_in(&store, &crypto, "anna", PASSWORD, "github_pat_anna")).unwrap();

    block_on(save_account(&store, &crypto, &mut phone, |k| k.remove("budget", ID, LATER))).unwrap();
    // The laptop still has it and saves something else.
    block_on(save_account(&store, &crypto, &mut laptop, |k| {
        k.rename("budget", OTHER, "egal", LATER);
    }))
    .unwrap();
    assert!(laptop.keyring.get("budget", ID).is_none());
    let removed = laptop.keyring.spaces.iter().find(|e| e.id == ID).unwrap();
    assert!(removed.removed && removed.key.is_empty());
}

#[test]
fn the_newer_entry_wins_when_merging() {
    let crypto = TestCrypto::new();
    let mut old = Keyring::default();
    old.put(entry(&crypto, ID, "Alt", NOW));
    let mut new = Keyring::default();
    new.put(entry(&crypto, ID, "Neu", LATER));
    assert_eq!(merge_keyrings(&old, &new).get("budget", ID).unwrap().name, "Neu");
    assert_eq!(merge_keyrings(&new, &old).get("budget", ID).unwrap().name, "Neu");
}

#[test]
fn a_device_with_an_old_password_key_is_turned_away() {
    let (store, crypto) = (MemoryStore::new(), TestCrypto::new());
    anna(&store, &crypto);
    let stranger = block_on(crypto.derive_key("ein anderes passwort", &new_kdf_params(&crypto, 1000))).unwrap();
    assert_eq!(block_on(load_account(&store, &crypto, "anna", stranger)).unwrap_err(), Error::Decryption);
}

#[test]
fn a_deleted_account_comes_back_and_still_opens() {
    use spaces_core::restore::{find_removed, restore_removed};
    let (store, crypto) = (MemoryStore::new(), TestCrypto::new());
    let mut account = anna(&store, &crypto);
    block_on(save_account(&store, &crypto, &mut account, |k| k.put(entry(&crypto, ID, "Budget", NOW)))).unwrap();
    let path = account_path("anna");
    let sha = block_on(store.read(&path)).unwrap().unwrap().sha;
    block_on(store.remove(&path, &sha, "Konto anna vom Admin gelöscht")).unwrap();
    let removed = block_on(find_removed(&store, "users")).unwrap();
    assert_eq!(removed.len(), 1);
    block_on(restore_removed(&store, &removed[0])).unwrap();
    let back = block_on(sign_in(&store, &crypto, "anna", PASSWORD, "github_pat_anna")).unwrap();
    assert!(back.keyring.get("budget", ID).is_some());
}

#[test]
fn only_listed_accounts_are_admins() {
    use spaces_core::account::is_admin;
    assert!(is_admin(OWNER));
    assert!(!is_admin("anna"));
    assert!(!is_admin("StemStem5000"));
}

// The account's own key, the recovery key and the settings.

fn first_version_account(store: &MemoryStore, crypto: &TestCrypto, keyring: &Keyring) {
    first_version_account_with(store, crypto, keyring, PASSWORD);
}

fn first_version_account_with(store: &MemoryStore, crypto: &TestCrypto, keyring: &Keyring, password: &str) {
    use spaces_core::crypto::encrypt_text;
    let kdf = new_kdf_params(crypto, 1000);
    let key = block_on(crypto.derive_key(password, &kdf)).unwrap();
    let plain = serde_json::to_string(keyring).unwrap();
    let encrypted = block_on(encrypt_text(crypto, &key, &plain, "spaces-account:v1:anna")).unwrap();
    let fingerprint = block_on(token_fingerprint(crypto, "github_pat_anna")).unwrap();
    let file = serde_json::json!({
        "format": "spaces-account", "formatVersion": 1, "username": "anna", "tokens": [fingerprint],
        "kdf": kdf, "cipher": { "name": "AES-GCM", "iv": encrypted.iv }, "data": encrypted.data,
    });
    block_on(store.write(&account_path("anna"), &file.to_string(), None, "v1")).unwrap();
}

#[test]
fn a_new_account_has_an_id_and_a_recovery_key() {
    let (store, crypto) = (MemoryStore::new(), TestCrypto::new());
    let account = anna(&store, &crypto);
    assert_eq!(account.keyring.account_id.len(), 16);
    let code = &account.keyring.recovery_key;
    assert_eq!(code.len(), 39, "eight groups of four with dashes: {code}");
    let text = block_on(store.read(&account_path("anna"))).unwrap().unwrap().text;
    assert!(text.contains("\"formatVersion\": 2"));
    assert!(!text.contains(code.as_str()) && !text.contains(&normalize_recovery_key(code)));
    assert_eq!(account.member().unwrap().name, "anna");
}

#[test]
fn the_recovery_key_sets_a_new_password() {
    let (store, crypto) = (MemoryStore::new(), TestCrypto::new());
    let mut account = anna(&store, &crypto);
    let added = entry(&crypto, ID, "Budget 27", NOW);
    block_on(save_account(&store, &crypto, &mut account, |k| k.put(added.clone()))).unwrap();
    let code = account.keyring.recovery_key.to_lowercase().replace('-', " ");

    let wrong =
        block_on(recover_account(&store, &crypto, "anna", "AAAA-BBBB", "ein ganz neues kennzeichen", "t", 1000));
    assert!(wrong.is_err());
    let recovered =
        block_on(recover_account(&store, &crypto, "anna", &code, "ein ganz neues kennzeichen", "github_pat_neu", 1000))
            .unwrap();
    assert!(recovered.keyring.get("budget", ID).is_some());
    assert!(block_on(sign_in(&store, &crypto, "anna", PASSWORD, "github_pat_anna")).is_err());
    let again = block_on(sign_in(&store, &crypto, "anna", "ein ganz neues kennzeichen", "github_pat_anna")).unwrap();
    assert!(again.keyring.get("budget", ID).is_some());
    assert_eq!(block_on(find_account(&store, &crypto, "github_pat_neu")).unwrap().as_deref(), Some("anna"));
}

#[test]
fn a_new_password_keeps_other_devices_signed_in() {
    let (store, crypto) = (MemoryStore::new(), TestCrypto::new());
    let phone = anna(&store, &crypto);
    let mut laptop =
        block_on(change_password(&store, &crypto, "anna", PASSWORD, "noch eine andere zeile", "github_pat_anna", 1000))
            .unwrap();
    assert!(
        block_on(change_password(&store, &crypto, "anna", PASSWORD, "noch eine andere zeile", "github_pat_anna", 1000))
            .is_err()
    );
    // The phone still has the account's key.
    let mut reloaded = block_on(load_account(&store, &crypto, "anna", phone.key)).unwrap().unwrap();
    let added = entry(&crypto, ID, "A", NOW);
    block_on(save_account(&store, &crypto, &mut reloaded, |k| k.put(added.clone()))).unwrap();
    // A save on the laptop that conflicts takes the new state of the file.
    let other = entry(&crypto, OTHER, "B", NOW);
    block_on(save_account(&store, &crypto, &mut laptop, |k| k.put(other.clone()))).unwrap();
    let signed_in = block_on(sign_in(&store, &crypto, "anna", "noch eine andere zeile", "github_pat_anna")).unwrap();
    assert!(signed_in.keyring.get("budget", ID).is_some() && signed_in.keyring.get("budget", OTHER).is_some());
}

#[test]
fn the_recovery_key_can_be_shown_and_renewed() {
    let (store, crypto) = (MemoryStore::new(), TestCrypto::new());
    let account = anna(&store, &crypto);
    assert!(block_on(show_recovery_key(&store, &crypto, "anna", "falsches passwort", 1000)).is_err());
    let shown = block_on(show_recovery_key(&store, &crypto, "anna", PASSWORD, 1000)).unwrap();
    assert_eq!(shown.keyring.recovery_key, account.keyring.recovery_key);
    let renewed = block_on(renew_recovery_key(&store, &crypto, "anna", PASSWORD, 1000)).unwrap();
    assert_ne!(renewed.keyring.recovery_key, account.keyring.recovery_key);
    let old = &account.keyring.recovery_key;
    assert!(block_on(recover_account(&store, &crypto, "anna", old, "ein ganz neues kennzeichen", "t", 1000)).is_err());
    let new = &renewed.keyring.recovery_key;
    assert!(block_on(recover_account(&store, &crypto, "anna", new, "ein ganz neues kennzeichen", "t", 1000)).is_ok());
}

#[test]
fn a_new_username_moves_the_account() {
    let (store, crypto) = (MemoryStore::new(), TestCrypto::new());
    let phone = anna(&store, &crypto);
    block_on(create_account(&store, &crypto, "berta", PASSWORD, "github_pat_berta", 1000)).unwrap();
    assert!(block_on(change_username(&store, &crypto, "anna", PASSWORD, "berta", 1000)).is_err());
    let renamed = block_on(change_username(&store, &crypto, "anna", PASSWORD, "Anna.B", 1000)).unwrap();
    assert_eq!(renamed.username, "anna.b");
    assert_eq!(renamed.keyring.account_id, phone.keyring.account_id);
    assert!(block_on(store.read(&account_path("anna"))).unwrap().is_none());
    assert!(block_on(load_account(&store, &crypto, "anna", phone.key)).unwrap().is_none());
    assert_eq!(block_on(find_account(&store, &crypto, "github_pat_anna")).unwrap().as_deref(), Some("anna.b"));
    assert!(block_on(load_account(&store, &crypto, "anna.b", phone.key)).unwrap().is_some());
    assert!(block_on(change_username(&store, &crypto, OWNER, PASSWORD, "x1", 1000)).is_err());
}

#[test]
fn a_first_version_account_gets_its_own_key_when_signing_in() {
    let (store, crypto) = (MemoryStore::new(), TestCrypto::new());
    let mut keyring = Keyring::default();
    keyring.put(entry(&crypto, ID, "Alt", NOW));
    first_version_account(&store, &crypto, &keyring);
    // A device still signed in with the password's key reads it as before.
    let file = block_on(store.read(&account_path("anna"))).unwrap().unwrap().text;
    let kdf: spaces_core::KdfParams =
        serde_json::from_value(serde_json::from_str::<serde_json::Value>(&file).unwrap()["kdf"].clone()).unwrap();
    let old_key = block_on(crypto.derive_key(PASSWORD, &kdf)).unwrap();
    assert!(block_on(load_account(&store, &crypto, "anna", old_key)).unwrap().is_some());

    let account = block_on(sign_in_with(&store, &crypto, "anna", PASSWORD, "github_pat_anna", 1000)).unwrap();
    assert!(account.keyring.get("budget", ID).is_some());
    assert!(!account.keyring.recovery_key.is_empty() && !account.keyring.account_id.is_empty());
    let text = block_on(store.read(&account_path("anna"))).unwrap().unwrap().text;
    assert!(text.contains("\"formatVersion\": 2"));
    // The old device's key opens the account's key and goes on working.
    let reloaded = block_on(load_account(&store, &crypto, "anna", old_key)).unwrap().unwrap();
    assert_eq!(reloaded.key, account.key);
    assert!(reloaded.keyring.get("budget", ID).is_some());
}

/// The published login of the account, if any: (name, text).
fn published_as(store: &MemoryStore, username: &str) -> Option<(String, String)> {
    let text = block_on(store.read(&account_path(username))).unwrap()?.text;
    let file = parse_account_file(&text, username).unwrap();
    published_login(&file).map(|(name, p)| (name, serde_json::to_string(&p).unwrap()))
}

fn published(store: &MemoryStore, _crypto: &TestCrypto, username: &str) -> Option<String> {
    published_as(store, username).map(|(_, text)| text)
}

#[test]
fn guessable_passwords_are_refused() {
    for weak in [
        "kurz",
        "Sommer2024!!",
        "SommerFerien2024!",
        "passwort passwort",
        "abcdefghijklmnopqrs",
        "aaaaaaaaaaaaaaaaaaaa",
        "anna anna anna anna",
    ] {
        assert!(new_password_problem(weak, "anna").is_some(), "{weak} passes");
    }
    for strong in [PASSWORD, "kidnog-Tezgy7-paqpob", "x7#Kp9!mQ2vL", "tisch lampe regen vogel"] {
        assert_eq!(new_password_problem(strong, "anna"), None, "{strong} fails");
    }
    let weak = block_on(create_account(&MemoryStore::new(), &TestCrypto::new(), "anna", "Sommer2024!!", "t", 1000));
    assert!(weak.unwrap_err().to_string().contains("zu leicht"));
}

#[test]
fn a_new_browser_signs_in_with_the_published_login() {
    let (store, crypto) = (MemoryStore::new(), TestCrypto::new());
    let secret = LoginSecret { token: "github_pat_anna".into(), expires: Some("2027-06-30".into()) };
    block_on(create_account(&store, &crypto, "anna", PASSWORD, secret.clone(), 1000)).unwrap();
    let text = published(&store, &crypto, "anna").unwrap();
    assert!(!text.contains("github_pat_anna") && !text.contains("anna"));
    assert_eq!(block_on(open_published_login(&crypto, " Anna ", PASSWORD, &text)).unwrap(), secret);
    let wrong = block_on(open_published_login(&crypto, "anna", "falsches passwort", &text)).unwrap_err();
    assert_eq!(wrong.to_string(), "Benutzername oder Passwort stimmt nicht.");
    // Another account's file does not open under this name.
    assert!(block_on(open_published_login(&crypto, "bert", PASSWORD, &text)).is_err());
    // Published under a name only the password leads to.
    let (name, _) = published_as(&store, "anna").unwrap();
    assert_eq!(name, block_on(login_name(&crypto, "anna", PASSWORD, 1000)).unwrap());
    assert_eq!(name.len(), 64);
    assert_ne!(name, block_on(login_name(&crypto, "anna", "falsches passwort", 1000)).unwrap());
    assert_ne!(name, block_on(login_name(&crypto, "bert", PASSWORD, 1000)).unwrap());
}

#[test]
fn the_login_follows_new_tokens_passwords_and_names() {
    let (store, crypto) = (MemoryStore::new(), TestCrypto::new());
    anna(&store, &crypto);
    let token = |user: &str, password: &str| {
        let text = published(&store, &crypto, user).unwrap();
        block_on(open_published_login(&crypto, user, password, &text)).unwrap().token
    };
    // The old token expired: a new access link brings a new one.
    block_on(sign_in(&store, &crypto, "anna", PASSWORD, "github_pat_neu")).unwrap();
    assert_eq!(token("anna", PASSWORD), "github_pat_neu");
    // An older device signing in again changes nothing.
    block_on(sign_in(&store, &crypto, "anna", PASSWORD, "github_pat_anna")).unwrap();
    assert_eq!(token("anna", PASSWORD), "github_pat_neu");
    // A new password keeps the token, under a new name.
    let (before, _) = published_as(&store, "anna").unwrap();
    block_on(change_password(&store, &crypto, "anna", PASSWORD, "tisch lampe regen vogel", "github_pat_anna", 1000))
        .unwrap();
    assert_eq!(token("anna", "tisch lampe regen vogel"), "github_pat_neu");
    assert_eq!(
        published_as(&store, "anna").unwrap().0,
        block_on(login_name(&crypto, "anna", "tisch lampe regen vogel", 1000)).unwrap()
    );
    assert_ne!(published_as(&store, "anna").unwrap().0, before);
    block_on(change_username(&store, &crypto, "anna", "tisch lampe regen vogel", "anna.b", 1000)).unwrap();
    assert_eq!(token("anna.b", "tisch lampe regen vogel"), "github_pat_neu");
    // The recovery key cannot read the old login: this device's token replaces it.
    let code = block_on(show_recovery_key(&store, &crypto, "anna.b", "tisch lampe regen vogel", 1000))
        .unwrap()
        .keyring
        .recovery_key;
    block_on(recover_account(&store, &crypto, "anna.b", &code, PASSWORD, "github_pat_handy", 1000)).unwrap();
    assert_eq!(token("anna.b", PASSWORD), "github_pat_handy");
}

#[test]
fn a_weak_old_password_publishes_nothing() {
    let (store, crypto) = (MemoryStore::new(), TestCrypto::new());
    let weak = "zehnzeichen";
    first_version_account_with(&store, &crypto, &Keyring::default(), weak);
    block_on(sign_in_with(&store, &crypto, "anna", weak, "github_pat_anna", 1000)).unwrap();
    assert!(published(&store, &crypto, "anna").is_none());
    let refused = block_on(enable_login(&store, &crypto, "anna", weak, "github_pat_anna", 1000)).unwrap_err();
    assert_eq!(refused.to_string(), weak_password());
    // A wrong password is not called weak.
    let wrong = block_on(enable_login(&store, &crypto, "anna", "falsch", "github_pat_anna", 1000)).unwrap_err();
    assert_eq!(wrong.to_string(), "Benutzername oder Passwort stimmt nicht.");
    // A new, strong password brings it, with this device's token.
    block_on(change_password(&store, &crypto, "anna", weak, PASSWORD, "github_pat_anna", 1000)).unwrap();
    let text = published(&store, &crypto, "anna").unwrap();
    assert_eq!(block_on(open_published_login(&crypto, "anna", PASSWORD, &text)).unwrap().token, "github_pat_anna");
}

#[test]
fn a_strong_password_can_turn_the_login_on_later() {
    let (store, crypto) = (MemoryStore::new(), TestCrypto::new());
    first_version_account(&store, &crypto, &Keyring::default());
    // Like a device that was signed in before logins existed.
    assert!(published(&store, &crypto, "anna").is_none());
    block_on(enable_login(&store, &crypto, "anna", PASSWORD, "github_pat_anna", 1000)).unwrap();
    assert!(published(&store, &crypto, "anna").is_some());
}

#[test]
fn a_login_of_the_first_days_gets_a_name() {
    let (store, crypto) = (MemoryStore::new(), TestCrypto::new());
    anna(&store, &crypto);
    // As written before logins had names: not published.
    let path = account_path("anna");
    let current = block_on(store.read(&path)).unwrap().unwrap();
    let mut raw: serde_json::Value = serde_json::from_str(&current.text).unwrap();
    raw["login"].as_object_mut().unwrap().remove("name");
    block_on(store.write(&path, &raw.to_string(), Some(&current.sha), "alt")).unwrap();
    assert!(published(&store, &crypto, "anna").is_none());
    // Entering the password once (settings, or signing in) names it and keeps the token.
    block_on(enable_login(&store, &crypto, "anna", PASSWORD, "github_pat_anderes", 1000)).unwrap();
    let text = published(&store, &crypto, "anna").unwrap();
    assert_eq!(block_on(open_published_login(&crypto, "anna", PASSWORD, &text)).unwrap().token, "github_pat_anna");
}

// Passkeys (see `spaces_core::passkey`).

fn passkey(crypto: &TestCrypto, secret: u8) -> NewPasskey {
    NewPasskey {
        keys: block_on(passkey_keys(crypto, &[secret; 32])).unwrap(),
        credential: format!("cred-{secret}"),
        label: " iPhone ".into(),
        created_at: NOW.into(),
    }
}

/// Like the workflow and a new browser: username and token from the published login.
fn passkey_login(store: &MemoryStore, crypto: &TestCrypto, username: &str, new: &NewPasskey) -> Option<PasskeySecret> {
    let text = block_on(store.read(&account_path(username))).unwrap()?.text;
    let published = published_passkey(&parse_account_file(&text, username).unwrap(), &new.keys.name)?;
    let text = serde_json::to_string(&published).unwrap();
    assert!(!text.contains("github_pat") && !text.contains(username));
    Some(block_on(open_published_passkey(crypto, &new.keys, &text)).unwrap())
}

#[test]
fn a_passkey_opens_the_account_without_name_and_password() {
    let (store, crypto) = (MemoryStore::new(), TestCrypto::new());
    let mut account = anna(&store, &crypto);
    let added = entry(&crypto, ID, "Budget 27", NOW);
    block_on(save_account(&store, &crypto, &mut account, |k| k.put(added.clone()))).unwrap();
    let phone = passkey(&crypto, 1);
    assert!(block_on(add_passkey(&store, &crypto, "anna", "falsch", &phone, "x", 1000)).is_err());
    let saved = block_on(add_passkey(&store, &crypto, "anna", PASSWORD, &phone, "github_pat_x", 1000)).unwrap();
    assert_eq!(saved.keyring.passkeys[0].label, "iPhone");

    let secret = passkey_login(&store, &crypto, "anna", &phone).unwrap();
    // The account's token, not the one of the device that added the passkey.
    assert_eq!((secret.username.as_str(), secret.login.token.as_str()), ("anna", "github_pat_anna"));
    let opened = block_on(sign_in_with_passkey(&store, &crypto, "anna", &phone.keys, "github_pat_anna")).unwrap();
    assert_eq!(opened.key, account.key);
    assert!(opened.keyring.get("budget", ID).is_some());

    // Neither its key nor what it is called is readable in the file.
    let text = block_on(store.read(&account_path("anna"))).unwrap().unwrap().text;
    for hidden in ["iPhone", "cred-1", saved.keyring.passkeys[0].key.as_str()] {
        assert!(!text.contains(hidden), "{hidden} is readable");
    }
    // Another passkey opens nothing.
    let foreign = passkey(&crypto, 2);
    assert!(passkey_login(&store, &crypto, "anna", &foreign).is_none());
    assert!(block_on(sign_in_with_passkey(&store, &crypto, "anna", &foreign.keys, "github_pat_anna")).is_err());
    assert!(block_on(passkey_keys(&crypto, &[1; 16])).is_err());
}

#[test]
fn passkeys_follow_new_tokens_passwords_and_names() {
    let (store, crypto) = (MemoryStore::new(), TestCrypto::new());
    anna(&store, &crypto);
    let (phone, laptop) = (passkey(&crypto, 1), passkey(&crypto, 2));
    for new in [&phone, &laptop] {
        block_on(add_passkey(&store, &crypto, "anna", PASSWORD, new, "x", 1000)).unwrap();
    }
    let check = |user: &str, token: &str| {
        for new in [&phone, &laptop] {
            let secret = passkey_login(&store, &crypto, user, new).unwrap();
            assert_eq!((secret.username.as_str(), secret.login.token.as_str()), (user, token));
            block_on(sign_in_with_passkey(&store, &crypto, user, &new.keys, token)).unwrap();
        }
    };
    block_on(sign_in(&store, &crypto, "anna", PASSWORD, "github_pat_neu")).unwrap();
    check("anna", "github_pat_neu");
    let next = "tisch lampe regen vogel";
    block_on(change_password(&store, &crypto, "anna", PASSWORD, next, "x", 1000)).unwrap();
    check("anna", "github_pat_neu");
    block_on(change_username(&store, &crypto, "anna", next, "anna.b", 1000)).unwrap();
    check("anna.b", "github_pat_neu");
    let code = block_on(show_recovery_key(&store, &crypto, "anna.b", next, 1000)).unwrap().keyring.recovery_key;
    block_on(recover_account(&store, &crypto, "anna.b", &code, PASSWORD, "github_pat_handy", 1000)).unwrap();
    check("anna.b", "github_pat_handy");
}

#[test]
fn a_removed_passkey_stays_removed() {
    let (store, crypto) = (MemoryStore::new(), TestCrypto::new());
    anna(&store, &crypto);
    let (phone, laptop) = (passkey(&crypto, 1), passkey(&crypto, 2));
    block_on(add_passkey(&store, &crypto, "anna", PASSWORD, &phone, "x", 1000)).unwrap();
    // A device that still knows the first one only.
    let mut old = block_on(sign_in_with_passkey(&store, &crypto, "anna", &phone.keys, "github_pat_anna")).unwrap();
    block_on(add_passkey(&store, &crypto, "anna", PASSWORD, &laptop, "x", 1000)).unwrap();
    block_on(remove_passkey(&store, &crypto, "anna", old.key, &phone.keys.name)).unwrap().unwrap();
    let added = entry(&crypto, ID, "Budget 27", LATER);
    block_on(save_account(&store, &crypto, &mut old, |k| k.put(added.clone()))).unwrap();

    assert!(block_on(sign_in_with_passkey(&store, &crypto, "anna", &phone.keys, "github_pat_anna")).is_err());
    let kept = block_on(sign_in_with_passkey(&store, &crypto, "anna", &laptop.keys, "github_pat_anna")).unwrap();
    assert_eq!(kept.keyring.passkeys.len(), 1);
    assert!(kept.keyring.get("budget", ID).is_some());
}

fn file_of(store: &MemoryStore, username: &str) -> serde_json::Value {
    let text = block_on(store.read(&account_path(username))).unwrap().unwrap().text;
    serde_json::from_str(&text).unwrap()
}

#[test]
fn apps_from_before_passkeys_cannot_open_such_an_account() {
    let (store, crypto) = (MemoryStore::new(), TestCrypto::new());
    anna(&store, &crypto);
    assert_eq!(file_of(&store, "anna")["formatVersion"], 2);
    let phone = passkey(&crypto, 1);
    let saved = block_on(add_passkey(&store, &crypto, "anna", PASSWORD, &phone, "x", 1000)).unwrap();
    assert_eq!(file_of(&store, "anna")["formatVersion"], 3);
    assert!(!saved.is_unprotected());
    // A device that was signed in before keeps its key.
    assert!(block_on(load_account(&store, &crypto, "anna", saved.key)).unwrap().is_some());
    // Without passkeys the old version is enough again.
    block_on(remove_passkey(&store, &crypto, "anna", saved.key, &phone.keys.name)).unwrap();
    assert_eq!(file_of(&store, "anna")["formatVersion"], 2);
    // A version from the future is not called damaged.
    let mut newer = file_of(&store, "anna");
    newer["formatVersion"] = 5.into();
    assert!(parse_account_file(&newer.to_string(), "anna").unwrap_err().to_string().contains("neueren Version"));
}

#[test]
fn an_account_goes_on_without_its_password() {
    let (store, crypto) = (MemoryStore::new(), TestCrypto::new());
    let account = anna(&store, &crypto);
    let (phone, laptop) = (passkey(&crypto, 1), passkey(&crypto, 2));
    block_on(add_passkey(&store, &crypto, "anna", PASSWORD, &phone, "x", 1000)).unwrap();
    let code = account.keyring.recovery_key.clone();
    assert_eq!(block_on(ways_in(&store, "anna")).unwrap(), (true, true));
    assert!(block_on(remove_password(&store, &crypto, "anna", &laptop.keys)).is_err());
    let without = block_on(remove_password(&store, &crypto, "anna", &phone.keys)).unwrap();
    assert!(!without.has_password());
    assert_eq!(without.keyring.recovery_key, code);
    assert_eq!(block_on(ways_in(&store, "anna")).unwrap(), (false, true));
    let file = file_of(&store, "anna");
    for gone in ["kdf", "wrappedKey", "login"] {
        assert!(file.get(gone).is_none(), "{gone} is still there");
    }
    assert!(published(&store, &crypto, "anna").is_none());
    assert!(block_on(sign_in(&store, &crypto, "anna", PASSWORD, "github_pat_anna")).is_err());
    // Other devices stay signed in and can save.
    let mut other = block_on(load_account(&store, &crypto, "anna", account.key)).unwrap().unwrap();
    let added = entry(&crypto, ID, "Budget 27", NOW);
    block_on(save_account(&store, &crypto, &mut other, |k| k.put(added.clone()))).unwrap();

    // The last passkey stays; the passkey does what the password did.
    assert!(block_on(remove_passkey(&store, &crypto, "anna", account.key, &phone.keys.name)).is_err());
    let shown = block_on(show_recovery_key(&store, &crypto, "anna", &phone.keys, 1000)).unwrap();
    assert_eq!(shown.keyring.recovery_key, code);
    block_on(add_passkey(&store, &crypto, "anna", &phone.keys, &laptop, "x", 1000)).unwrap();
    block_on(remove_passkey(&store, &crypto, "anna", account.key, &phone.keys.name)).unwrap();
    block_on(change_username(&store, &crypto, "anna", &laptop.keys, "anna.b", 1000)).unwrap();
    assert_eq!(passkey_login(&store, &crypto, "anna.b", &laptop).unwrap().login.token, "github_pat_anna");
    let renewed = block_on(renew_recovery_key(&store, &crypto, "anna.b", &laptop.keys, 1000)).unwrap();
    assert_ne!(renewed.keyring.recovery_key, code);

    // Without a password for good: neither a passkey nor the recovery key brings one back.
    let code = renewed.keyring.recovery_key;
    assert!(block_on(change_password(&store, &crypto, "anna.b", &laptop.keys, PASSWORD, "x", 1000)).is_err());
    assert!(block_on(recover_account(&store, &crypto, "anna.b", &code, PASSWORD, "github_pat_anna", 1000)).is_err());
    // All passkeys lost: the recovery key brings a new one, also with a new token.
    assert!(block_on(check_recovery_key(&store, &crypto, "anna.b", "FALSCH")).is_err());
    let (id, existing) = block_on(check_recovery_key(&store, &crypto, "anna.b", &code)).unwrap();
    assert_eq!((id, existing), (account.keyring.account_id.clone(), vec!["cred-2".to_owned()]));
    let tablet = passkey(&crypto, 3);
    let back = block_on(recover_with_passkey(&store, &crypto, "anna.b", &code, &tablet, "github_pat_neu")).unwrap();
    assert!(!back.has_password() && back.key == account.key && back.keyring.get("budget", ID).is_some());
    for new in [&laptop, &tablet] {
        assert_eq!(passkey_login(&store, &crypto, "anna.b", new).unwrap().login.token, "github_pat_neu");
    }
}

#[test]
fn a_new_token_arrives_with_a_passkey() {
    let (store, crypto) = (MemoryStore::new(), TestCrypto::new());
    anna(&store, &crypto);
    let phone = passkey(&crypto, 1);
    block_on(add_passkey(&store, &crypto, "anna", PASSWORD, &phone, "x", 1000)).unwrap();
    assert_eq!(block_on(find_passkey_account(&store, &phone.keys)).unwrap(), "anna");
    assert!(block_on(find_passkey_account(&store, &passkey(&crypto, 2).keys)).is_err());
    block_on(sign_in_with_passkey(&store, &crypto, "anna", &phone.keys, "github_pat_neu")).unwrap();
    assert_eq!(passkey_login(&store, &crypto, "anna", &phone).unwrap().login.token, "github_pat_neu");
    assert_eq!(block_on(find_account(&store, &crypto, "github_pat_neu")).unwrap().as_deref(), Some("anna"));
    // The password's login held the expired token: entering the password brings it back with the new one.
    assert!(published(&store, &crypto, "anna").is_none());
    block_on(enable_login(&store, &crypto, "anna", PASSWORD, "github_pat_neu", 1000)).unwrap();
    let text = published(&store, &crypto, "anna").unwrap();
    assert_eq!(block_on(open_published_login(&crypto, "anna", PASSWORD, &text)).unwrap().token, "github_pat_neu");
    // With a password, the username takes the password.
    assert!(block_on(change_username(&store, &crypto, "anna", &phone.keys, "anna.b", 1000)).is_err());
}

#[test]
fn a_new_account_can_start_with_a_passkey_alone() {
    let (store, crypto) = (MemoryStore::new(), TestCrypto::new());
    let phone = passkey(&crypto, 1);
    let make =
        |name: &str, token: &str| block_on(create_account_with_passkey(&store, &crypto, name, ID, &phone, token, 1000));
    let account = make(" Anna ", "github_pat_anna").unwrap();
    assert_eq!((account.username.as_str(), account.keyring.account_id.as_str()), ("anna", ID));
    assert!(!account.has_password() && !account.keyring.recovery_key.is_empty());
    assert_eq!(passkey_login(&store, &crypto, "anna", &phone).unwrap().login.token, "github_pat_anna");
    let opened = block_on(sign_in_with_passkey(&store, &crypto, "anna", &phone.keys, "github_pat_anna")).unwrap();
    assert_eq!(opened.key, account.key);
    assert!(make("anna", "github_pat_bert").unwrap_err().to_string().contains("Benutzernamen"));
    assert!(make("bert", "github_pat_anna").is_err());
}

#[test]
fn accounts_from_the_first_day_of_passkeys_get_protected() {
    let (store, crypto) = (MemoryStore::new(), TestCrypto::new());
    anna(&store, &crypto);
    let phone = passkey(&crypto, 1);
    let saved = block_on(add_passkey(&store, &crypto, "anna", PASSWORD, &phone, "x", 1000)).unwrap();
    // As the first day wrote it: passkeys in version 2.
    let mut file = file_of(&store, "anna");
    let (iv, data) = (file["cipher"]["iv"].as_str().unwrap(), file["data"].as_str().unwrap());
    let keyring = block_on(decrypt_text(&crypto, &saved.key, iv, data, "spaces-account:v3:anna")).unwrap();
    let old = block_on(encrypt_text(&crypto, &saved.key, &keyring, "spaces-account:v2:anna")).unwrap();
    file["formatVersion"] = 2.into();
    file["cipher"]["iv"] = old.iv.into();
    file["data"] = old.data.into();
    block_on(store.write(&account_path("anna"), &file.to_string(), Some(&saved.sha), "alt")).unwrap();

    let mut account = block_on(load_account(&store, &crypto, "anna", saved.key)).unwrap().unwrap();
    assert!(account.is_unprotected());
    block_on(protect_passkeys(&store, &crypto, &mut account)).unwrap();
    assert!(!account.is_unprotected());
    assert_eq!(file_of(&store, "anna")["formatVersion"], 3);
    block_on(sign_in_with_passkey(&store, &crypto, "anna", &phone.keys, "github_pat_anna")).unwrap();
    block_on(sign_in(&store, &crypto, "anna", PASSWORD, "github_pat_anna")).unwrap();
}

#[test]
fn recovering_with_a_passkey_drops_the_forgotten_password() {
    let (store, crypto) = (MemoryStore::new(), TestCrypto::new());
    let code = anna(&store, &crypto).keyring.recovery_key;
    let phone = passkey(&crypto, 1);
    let back = block_on(recover_with_passkey(&store, &crypto, "anna", &code, &phone, "github_pat_anna")).unwrap();
    assert!(!back.has_password());
    assert!(published(&store, &crypto, "anna").is_none());
    assert!(block_on(sign_in(&store, &crypto, "anna", PASSWORD, "github_pat_anna")).is_err());
    block_on(sign_in_with_passkey(&store, &crypto, "anna", &phone.keys, "github_pat_anna")).unwrap();
}
