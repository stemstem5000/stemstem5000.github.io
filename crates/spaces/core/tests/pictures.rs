//! Profile pictures: their file, the account and the list of members.

use spaces_core::account::{Keyring, create_account, load_account, merge_keyrings, save_account, sign_in};
use spaces_core::pictures::{MAX_PICTURE_LENGTH, Picture, is_picture, read_picture, remove_picture, write_picture};
use spaces_core::space::with_member;
use spaces_core::testing::{TestCrypto, block_on};
use spaces_core::{DataStore, MemoryStore};

const FACE: &str = "data:image/jpeg;base64,/9j/4AAQ";
const OTHER_FACE: &str = "data:image/jpeg;base64,/9j/4BBQ";
const PASSWORD: &str = "vier wörter sind gut";

#[test]
fn a_picture_is_encrypted_replaced_and_removed() {
    let (store, crypto) = (MemoryStore::new(), TestCrypto::new());
    let mine = Picture::new(&crypto);
    assert!(mine.is_valid());
    assert_eq!(block_on(read_picture(&store, &crypto, &mine)).unwrap(), None);
    block_on(write_picture(&store, &crypto, &mine, FACE)).unwrap();
    let path = format!("pictures/{}.json", mine.id);
    assert!(!block_on(store.read(&path)).unwrap().unwrap().text.contains("image"));
    assert_eq!(block_on(read_picture(&store, &crypto, &mine)).unwrap().as_deref(), Some(FACE));
    // Who has the id only sees nothing.
    let guessed = Picture { id: mine.id.clone(), ..Picture::new(&crypto) };
    assert!(block_on(read_picture(&store, &crypto, &guessed)).is_err());
    block_on(write_picture(&store, &crypto, &mine, OTHER_FACE)).unwrap();
    assert_eq!(block_on(read_picture(&store, &crypto, &mine)).unwrap().as_deref(), Some(OTHER_FACE));
    block_on(remove_picture(&store, &mine)).unwrap();
    assert_eq!(block_on(read_picture(&store, &crypto, &mine)).unwrap(), None);
    block_on(remove_picture(&store, &mine)).unwrap();
}

#[test]
fn only_small_jpegs_are_pictures() {
    assert!(is_picture(FACE));
    assert!(!is_picture("https://example.com/a.jpg"));
    assert!(!is_picture("data:image/svg+xml;base64,/9j/4AAQ"));
    assert!(!is_picture("data:image/jpeg;base64,\" onerror=\""));
    assert!(!is_picture(&format!("{FACE}{}", "AAAA".repeat(MAX_PICTURE_LENGTH / 4))));
    let crypto = TestCrypto::new();
    assert!(!Picture { id: "../users/anna".into(), ..Picture::new(&crypto) }.is_valid());
}

#[test]
fn the_account_keeps_the_picture_and_older_apps_out() {
    let (store, crypto) = (MemoryStore::new(), TestCrypto::new());
    let mut account = block_on(create_account(&store, &crypto, "anna", PASSWORD, "github_pat_anna", 1000)).unwrap();
    let picture = Picture::new(&crypto);
    block_on(save_account(&store, &crypto, &mut account, |k| {
        k.picture = Some(picture.clone());
        k.picture_at = "2026-12-25T10:00:00.000Z".into();
    }))
    .unwrap();
    let file = block_on(store.read("users/anna.json")).unwrap().unwrap().text;
    assert!(file.contains("\"formatVersion\": 4"));
    let again = block_on(load_account(&store, &crypto, "anna", account.key)).unwrap().unwrap();
    assert_eq!(again.member().unwrap().picture, Some(picture.clone()));
    let signed_in = block_on(sign_in(&store, &crypto, "anna", PASSWORD, "github_pat_anna")).unwrap();
    assert_eq!(signed_in.keyring.picture, Some(picture));
}

#[test]
fn the_newer_picture_wins_also_when_removed() {
    let crypto = TestCrypto::new();
    let with =
        Keyring { picture: Some(Picture::new(&crypto)), picture_at: "2026-12-25T10".into(), ..Keyring::default() };
    let without = Keyring { picture_at: "2026-12-25T11".into(), ..Keyring::default() };
    assert_eq!(merge_keyrings(&with, &without).picture, None);
    assert_eq!(merge_keyrings(&without, &with).picture, None);
    assert_eq!(merge_keyrings(&Keyring::default(), &with).picture, with.picture);
}

#[test]
fn a_new_picture_updates_the_list_of_members() {
    let (store, crypto) = (MemoryStore::new(), TestCrypto::new());
    let account = block_on(create_account(&store, &crypto, "anna", PASSWORD, "github_pat_anna", 1000)).unwrap();
    let before = account.member().unwrap();
    let after = spaces_core::space::Member { picture: Some(Picture::new(&crypto)), ..before.clone() };
    assert_eq!(with_member(&[before], &after), Some(vec![after.clone()]));
    assert_eq!(with_member(&[after.clone()], &after), None);
}
