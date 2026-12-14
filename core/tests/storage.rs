//! Ported from the Vitest storage tests (householdSync, photos, planDocument, publicRecipes, registry).

mod common;

use std::collections::HashMap;

use common::{MONDAY, TestCrypto, block_on, test_plan};
use mahlzeiten_core::links::Commit;
use mahlzeiten_core::storage::crypto::{decrypt_text, encrypt_text, new_kdf_params};
use mahlzeiten_core::storage::encoding::{bytes_to_base64, from_base64_url, to_base64_url};
use mahlzeiten_core::storage::household::{
    Cipher, Household, HouseholdContent, HouseholdFile, Synced, create_household, encrypt_household, find_restorable,
    household_path, load_household, load_version, restore_household, save_household, serialize_household_file,
};
use mahlzeiten_core::storage::photos::{
    decrypt_photo, encrypt_photo, photo_path, read_shared_photo, write_shared_photo,
};
use mahlzeiten_core::storage::plan_document::{
    MAX_REVISIONS, Photos, append_revision, create_document, is_changed_elsewhere, latest_revision, parse_document,
    referenced_photo_ids, restore_revision, serialize_document,
};
use mahlzeiten_core::storage::public_recipes::{
    content_photo_id, ensure_signing_key, first_public_key, list_recipes, public_key_path, public_photo_path,
    publish_recipe, read_public_photo, recipe_path, signing_secret_path, withdraw_recipe,
};
use mahlzeiten_core::storage::registry::{
    REGISTRY_PATH, RegistryEntry, keys_match, load_registry, sign_registry, verify_registry,
};
use mahlzeiten_core::storage::{Crypto, DataStore, DirEntry, Error, KdfParams, MemoryStore, RemoteFile};
use mahlzeiten_core::{
    EntryContent, Meal, Publication, add_meal, apply_recipe_updates, detach_meal, import_recipe, set_entry,
    update_meal, validate_meal_plan_value,
};
use serde_json::{Value, json};

const NOW: &str = "2026-12-13T10:00:00.000Z";
const ID: &str = "0123456789abcdef";
const OTHER: &str = "fedcba9876543210";
type Key = [u8; 32];

/// Few iterations keep the tests fast; the app uses 600 000.
fn setup(crypto: &TestCrypto, id: &str, passphrase: &str) -> (KdfParams, Household<Key>) {
    let kdf = new_kdf_params(crypto, 1000);
    let key = block_on(crypto.derive_key(passphrase, &kdf)).unwrap();
    (kdf, Household { id: id.into(), key })
}

fn read(store: &impl DataStore, path: &str) -> RemoteFile {
    block_on(store.read(path)).unwrap().unwrap()
}

/// Writes text as the newest version, like someone with a token.
fn overwrite(store: &MemoryStore, path: &str, text: &str) -> String {
    let sha = block_on(store.read(path)).unwrap().map(|f| f.sha);
    block_on(store.write(path, text, sha.as_deref(), "")).unwrap()
}

// Household storage

#[test]
fn stores_the_plan_encrypted_and_reads_it_back() {
    let (crypto, store) = (TestCrypto::new(), MemoryStore::new());
    let (kdf, household) = setup(&crypto, ID, "geheim");
    block_on(create_household(&store, &crypto, &household, &kdf, test_plan(), NOW)).unwrap();
    assert!(!read(&store, &household_path(ID)).text.contains("Lasagne"));
    assert_eq!(block_on(load_household(&store, &crypto, &household, 0)).unwrap().unwrap().plan, test_plan());
}

#[test]
fn cannot_be_read_with_a_wrong_passphrase() {
    let (crypto, store) = (TestCrypto::new(), MemoryStore::new());
    let (kdf, household) = setup(&crypto, ID, "geheim");
    block_on(create_household(&store, &crypto, &household, &kdf, test_plan(), NOW)).unwrap();
    let wrong = Household { id: ID.into(), key: block_on(crypto.derive_key("falsch", &kdf)).unwrap() };
    assert_eq!(block_on(load_household(&store, &crypto, &wrong, 0)).unwrap_err(), Error::Decryption);
}

#[test]
fn rejects_a_file_copied_from_another_household() {
    let (crypto, store) = (TestCrypto::new(), MemoryStore::new());
    let (kdf, household) = setup(&crypto, ID, "geheim");
    block_on(create_household(&store, &crypto, &household, &kdf, test_plan(), NOW)).unwrap();
    let copied = read(&store, &household_path(ID)).text;
    overwrite(&store, &household_path(OTHER), &copied);
    let other = Household { id: OTHER.into(), key: household.key };
    assert!(matches!(block_on(load_household(&store, &crypto, &other, 0)), Err(Error::InvalidHouseholdFile(_))));
    overwrite(&store, &household_path(OTHER), &copied.replacen(ID, OTHER, 1));
    assert_eq!(block_on(load_household(&store, &crypto, &other, 0)).unwrap_err(), Error::Decryption);
}

#[test]
fn does_not_create_a_household_twice() {
    let (crypto, store) = (TestCrypto::new(), MemoryStore::new());
    let (kdf, household) = setup(&crypto, ID, "geheim");
    block_on(create_household(&store, &crypto, &household, &kdf, test_plan(), NOW)).unwrap();
    let again = block_on(create_household(&store, &crypto, &household, &kdf, test_plan(), NOW));
    assert_eq!(again.unwrap_err(), Error::Conflict);
}

#[test]
fn merges_changes_made_on_two_devices_at_the_same_time() {
    let (crypto, store) = (TestCrypto::new(), MemoryStore::new());
    let (kdf, household) = setup(&crypto, ID, "geheim");
    let base = block_on(create_household(&store, &crypto, &household, &kdf, test_plan(), NOW)).unwrap();

    // Device A plans Monday and saves first.
    let mut plan_a = base.plan.clone();
    set_entry(&mut plan_a, MONDAY, "slot-2", Some(EntryContent::Meal("meal-1".into())), false);
    block_on(save_household(&store, &crypto, &household, &base, plan_a, NOW)).unwrap();

    // Device B, still on the old state, adds a meal and renames another.
    let mut plan_b = base.plan.clone();
    add_meal(&mut plan_b, "Suppe");
    update_meal(&mut plan_b, "meal-2", |m| m.name = "Thai-Curry".into());
    let result = block_on(save_household(&store, &crypto, &household, &base, plan_b, NOW)).unwrap();

    assert!(result.merged);
    let latest = block_on(load_household(&store, &crypto, &household, 0)).unwrap().unwrap().plan;
    assert_eq!(latest.entries.len(), 1);
    assert!(latest.meals.iter().any(|m| m.name == "Suppe"));
    assert_eq!(latest.meal("meal-2").unwrap().name, "Thai-Curry");
    assert_eq!(store.versions(&household_path(ID)).len(), 3);
}

#[test]
fn keeps_every_version_readable() {
    let (crypto, store) = (TestCrypto::new(), MemoryStore::new());
    let (kdf, household) = setup(&crypto, ID, "geheim");
    let first = block_on(create_household(&store, &crypto, &household, &kdf, test_plan(), NOW)).unwrap();
    let mut more = test_plan();
    add_meal(&mut more, "Suppe");
    block_on(save_household(&store, &crypto, &household, &first, more, NOW)).unwrap();
    let history: Vec<Commit> = block_on(store.history(&household_path(ID), 1)).unwrap();
    let (newest, oldest) = (&history[0], &history[1]);
    let old = block_on(load_version(&store, &crypto, &household, &oldest.sha)).unwrap().unwrap();
    assert_eq!(old.plan, test_plan());
    let new = block_on(load_version(&store, &crypto, &household, &newest.sha)).unwrap().unwrap();
    assert_eq!(new.plan.meals.len(), test_plan().meals.len() + 1);
}

// Protection against old or forged files

struct ThreeVersions {
    crypto: TestCrypto,
    store: MemoryStore,
    kdf: KdfParams,
    household: Household<Key>,
    versions: [Synced; 3],
    texts: Vec<String>,
}

/// Three saves: revisions 1, 2, 3.
fn three_versions() -> ThreeVersions {
    let (crypto, store) = (TestCrypto::new(), MemoryStore::new());
    let (kdf, household) = setup(&crypto, ID, "geheim");
    let v1 = block_on(create_household(&store, &crypto, &household, &kdf, test_plan(), NOW)).unwrap();
    let mut plan = test_plan();
    add_meal(&mut plan, "Suppe");
    let v2 = block_on(save_household(&store, &crypto, &household, &v1, plan, NOW)).unwrap().synced;
    let mut plan = v2.plan.clone();
    add_meal(&mut plan, "Pizza");
    let v3 = block_on(save_household(&store, &crypto, &household, &v2, plan, NOW)).unwrap().synced;
    let texts = store.versions(&household_path(ID)).into_iter().map(|v| v.text).collect();
    ThreeVersions { crypto, store, kdf, household, versions: [v1, v2, v3], texts }
}

/// The device's stored key, for files made with its parameters.
fn key_of(key: Key, salt: String) -> impl Fn(KdfParams) -> std::future::Ready<Result<Option<Key>, Error>> {
    move |kdf: KdfParams| std::future::ready(Ok((kdf.salt == salt).then_some(key)))
}

#[test]
fn counts_the_revision_up_with_every_save() {
    let t = three_versions();
    assert_eq!(t.versions.map(|v| v.revision), [1, 2, 3]);
}

#[test]
fn rejects_an_old_version_written_back() {
    let t = three_versions();
    overwrite(&t.store, &household_path(ID), &t.texts[0]);
    let loaded = block_on(load_household(&t.store, &t.crypto, &t.household, t.versions[2].revision));
    assert_eq!(loaded.unwrap_err(), Error::Rollback { found: 1, expected: 3 });
    // Without knowing the newer revision the old file still opens: the check needs what the device has seen.
    assert_eq!(block_on(load_household(&t.store, &t.crypto, &t.household, 0)).unwrap().unwrap().revision, 1);
}

#[test]
fn does_not_merge_an_old_version_written_back_while_saving() {
    let t = three_versions();
    overwrite(&t.store, &household_path(ID), &t.texts[0]);
    let mut plan = t.versions[2].plan.clone();
    add_meal(&mut plan, "Rösti");
    let saved = block_on(save_household(&t.store, &t.crypto, &t.household, &t.versions[2], plan, NOW));
    assert!(matches!(saved, Err(Error::Rollback { .. })));
}

#[test]
fn treats_files_from_before_the_counter_as_revision_0() {
    let (crypto, store) = (TestCrypto::new(), MemoryStore::new());
    let (kdf, household) = setup(&crypto, ID, "geheim");
    let text = json!({ "plan": test_plan(), "savedAt": "" }).to_string();
    let encrypted =
        block_on(encrypt_text(&crypto, &household.key, &text, &format!("meal-plan-household:v1:{ID}"))).unwrap();
    let legacy = HouseholdFile {
        format: "meal-plan-household".into(),
        format_version: 1,
        household_id: ID.into(),
        kdf,
        cipher: Cipher { name: "AES-GCM".into(), iv: encrypted.iv },
        data: encrypted.data,
    };
    overwrite(&store, &household_path(ID), &serialize_household_file(&legacy));
    assert_eq!(block_on(load_household(&store, &crypto, &household, 0)).unwrap().unwrap().revision, 0);
}

#[test]
fn restores_the_newest_genuine_version_after_a_rollback() {
    let t = three_versions();
    let path = household_path(ID);
    overwrite(&t.store, &path, &t.texts[0]);
    let found = block_on(find_restorable(&t.store, &t.crypto, ID, key_of(t.household.key, t.kdf.salt.clone())))
        .unwrap()
        .unwrap();
    assert_eq!(found.revision, 3);
    let sha = read(&t.store, &path).sha;
    let restored = block_on(restore_household(&t.store, &t.crypto, &found, Some(&sha))).unwrap();
    assert_eq!(restored.plan, t.versions[2].plan);
    assert_eq!(block_on(load_household(&t.store, &t.crypto, &t.household, 3)).unwrap().unwrap().revision, 3);
}

#[test]
fn ignores_files_made_with_another_passphrase_and_broken_files() {
    let t = three_versions();
    let path = household_path(ID);
    let (intruder_kdf, intruder) = setup(&t.crypto, ID, "fremd");
    let content = HouseholdContent { plan: test_plan(), saved_at: String::new(), revision: 99 };
    let forged = block_on(encrypt_household(&t.crypto, &intruder.key, &intruder_kdf, ID, &content)).unwrap();
    overwrite(&t.store, &path, &serialize_household_file(&forged));
    overwrite(&t.store, &path, "{ kaputt");
    let found = block_on(find_restorable(&t.store, &t.crypto, ID, key_of(t.household.key, t.kdf.salt.clone())))
        .unwrap()
        .unwrap();
    assert_eq!(found.text, t.texts[2]);
}

/// GitHub: the file is gone, its history remains.
struct Deleted<'a>(&'a MemoryStore);

impl DataStore for Deleted<'_> {
    async fn read(&self, _path: &str) -> Result<Option<RemoteFile>, Error> {
        Ok(None)
    }
    async fn write(&self, path: &str, text: &str, sha: Option<&str>, message: &str) -> Result<String, Error> {
        self.0.write(path, text, sha, message).await
    }
    async fn history(&self, path: &str, page: usize) -> Result<Vec<Commit>, Error> {
        self.0.history(path, page).await
    }
    async fn read_at(&self, path: &str, commit_sha: &str) -> Result<Option<String>, Error> {
        self.0.read_at(path, commit_sha).await
    }
    async fn list(&self, dir: &str) -> Result<Vec<DirEntry>, Error> {
        self.0.list(dir).await
    }
    async fn remove(&self, path: &str, sha: &str, message: &str) -> Result<(), Error> {
        self.0.remove(path, sha, message).await
    }
}

#[test]
fn restores_a_deleted_file_with_the_passphrase_alone() {
    let t = three_versions();
    let crypto = &t.crypto;
    let derive = |kdf: KdfParams| async move { crypto.derive_key("geheim", &kdf).await.map(Some) };
    let found = block_on(find_restorable(&Deleted(&t.store), crypto, ID, derive)).unwrap().unwrap();
    assert_eq!(found.revision, 3);
    let sha = read(&t.store, &household_path(ID)).sha;
    let restored = block_on(restore_household(&t.store, crypto, &found, Some(&sha))).unwrap();
    assert_eq!(restored.plan, t.versions[2].plan);
}

#[test]
fn finds_nothing_with_a_wrong_passphrase() {
    let t = three_versions();
    let crypto = &t.crypto;
    let derive = |kdf: KdfParams| async move { crypto.derive_key("falsch", &kdf).await.map(Some) };
    assert!(block_on(find_restorable(&t.store, crypto, ID, derive)).unwrap().is_none());
}

// Photos

const PHOTO: &str = "data:image/jpeg;base64,/9j/4AAQSkZJRg==";
const PHOTO_ID: &str = "aaaaaaaaaaaaaaaa";

fn photo_key(crypto: &TestCrypto) -> Key {
    block_on(crypto.derive_key("eine lange passphrase", &new_kdf_params(crypto, 1000))).unwrap()
}

fn photos(entries: &[(&str, &str)]) -> Photos {
    entries.iter().map(|(id, url)| ((*id).to_owned(), Value::from(*url))).collect()
}

#[test]
fn meals_saved_before_recipes_and_photos_existed_get_an_empty_recipe_and_no_photo() {
    let mut old = serde_json::to_value(test_plan()).unwrap();
    for meal in old["meals"].as_array_mut().unwrap() {
        let meal = meal.as_object_mut().unwrap();
        meal.remove("recipe");
        meal.remove("photoId");
    }
    let plan = validate_meal_plan_value(old).unwrap();
    assert!(plan.meals.iter().all(|m| m.recipe.is_empty() && m.photo_id.is_none()));
}

#[test]
fn photos_in_the_local_file_are_written_with_the_document_and_read_back() {
    let mut plan = test_plan();
    plan.meals[0].photo_id = Some(PHOTO_ID.into());
    let doc = create_document("Test", plan, "Neu", "2026-12-14T10:00:00.000Z");
    assert_eq!(referenced_photo_ids(&doc, &[]), [PHOTO_ID]);
    let read = parse_document(&serialize_document(&doc, Some(&photos(&[(PHOTO_ID, PHOTO)])))).unwrap();
    assert_eq!(read.photos, Some(photos(&[(PHOTO_ID, PHOTO)])));
    // Without photos (e.g. the working copy in local storage) the key is left out entirely.
    assert!(!serialize_document(&read, Some(&Photos::new())).contains("photos"));
}

#[test]
fn photos_in_the_local_file_reject_anything_that_is_not_an_image() {
    let doc = create_document("Test", test_plan(), "Neu", "2026-12-14T10:00:00.000Z");
    let text = serialize_document(&doc, Some(&photos(&[(PHOTO_ID, "data:text/html;base64,PHNjcmlwdD4=")])));
    assert!(parse_document(&text).is_err());
}

#[test]
fn shared_photos_are_stored_encrypted_and_read_back() {
    let (crypto, store) = (TestCrypto::new(), MemoryStore::new());
    let key = photo_key(&crypto);
    let id = block_on(write_shared_photo(&store, &crypto, &key, ID, PHOTO)).unwrap();
    assert!(!read(&store, &photo_path(ID, &id)).text.contains("/9j/"));
    assert_eq!(block_on(read_shared_photo(&store, &crypto, &key, ID, &id)).unwrap().as_deref(), Some(PHOTO));
    assert_eq!(block_on(read_shared_photo(&store, &crypto, &key, ID, "bbbbbbbbbbbbbbbb")).unwrap(), None);
}

#[test]
fn shared_photos_do_not_open_with_another_key_or_under_another_id() {
    let crypto = TestCrypto::new();
    let key = photo_key(&crypto);
    let text = block_on(encrypt_photo(&crypto, &key, ID, PHOTO_ID, PHOTO)).unwrap();
    let other_key = photo_key(&crypto);
    assert_eq!(block_on(decrypt_photo(&crypto, &other_key, ID, PHOTO_ID, &text)).unwrap_err(), Error::Decryption);
    let other = "bbbbbbbbbbbbbbbb";
    assert!(matches!(block_on(decrypt_photo(&crypto, &key, ID, other, &text)), Err(Error::InvalidPhoto(_))));
    let swapped = text.replace(&format!("\"photoId\":\"{PHOTO_ID}\""), &format!("\"photoId\":\"{other}\""));
    assert_ne!(swapped, text);
    assert_eq!(block_on(decrypt_photo(&crypto, &key, ID, other, &swapped)).unwrap_err(), Error::Decryption);
}

// Plan document

const T0: &str = "2026-11-28T10:00:00.000Z";
const T1: &str = "2026-11-28T11:00:00.000Z";

#[test]
fn document_round_trips_through_json() {
    let doc = create_document("Test", test_plan(), "Neu", T0);
    assert_eq!(parse_document(&serialize_document(&doc, None)).unwrap(), doc);
}

#[test]
fn document_appends_and_restores_versions_without_losing_history() {
    let doc = create_document("Test", test_plan(), "Neu", T0);
    let mut more = test_plan();
    add_meal(&mut more, "Suppe");
    let changed = append_revision(&doc, &more, "Suppe", T1).unwrap();
    let restored = restore_revision(&changed, 1, T1).unwrap();
    assert_eq!(restored.revisions.iter().map(|r| r.version).collect::<Vec<_>>(), [1, 2, 3]);
    assert_eq!(latest_revision(&restored).plan, test_plan());
}

#[test]
fn document_keeps_only_the_newest_versions() {
    let mut doc = create_document("Test", test_plan(), "Neu", T0);
    for i in 0..MAX_REVISIONS + 5 {
        doc = append_revision(&doc, &test_plan(), &format!("Stand {i}"), T1).unwrap();
    }
    assert_eq!(doc.revisions.len(), MAX_REVISIONS);
    assert_eq!(doc.revisions[0].version, 7);
    assert_eq!(latest_revision(&doc).version, MAX_REVISIONS as u64 + 6);
    assert_eq!(parse_document(&serialize_document(&doc, None)).unwrap(), doc);
}

#[test]
fn document_rejects_broken_files() {
    assert!(matches!(parse_document("{"), Err(Error::InvalidDocument(_))));
    let doc = create_document("Test", test_plan(), "Neu", T0);
    let mut broken = serde_json::to_value(&doc).unwrap();
    let first = broken["revisions"][0].clone();
    broken["revisions"].as_array_mut().unwrap().push(first);
    assert!(matches!(parse_document(&broken.to_string()), Err(Error::InvalidDocument(_))));
}

#[test]
fn document_detects_changes_made_elsewhere() {
    let doc = create_document("Test", test_plan(), "Neu", T0);
    let elsewhere = append_revision(&doc, &test_plan(), "", T1).unwrap();
    assert!(!is_changed_elsewhere(&doc, &doc));
    assert!(is_changed_elsewhere(&doc, &elsewhere));
}

// Signing keys and published recipes

const A: &str = "aaaaaaaaaaaaaaaa";
const B: &str = "bbbbbbbbbbbbbbbb";
const PUBLISHED: &str = "2026-12-14T10:00:00.000Z";

fn household(crypto: &TestCrypto, id: &str) -> Household<Key> {
    setup(crypto, id, &format!("passphrase von {id}")).1
}

fn recipe_meal() -> Meal {
    let mut meal = test_plan().meals[1].clone();
    meal.recipe = "Zwiebeln anbraten …".into();
    meal.tags = vec!["vegetarisch".into()];
    meal
}

fn keys_of(
    store: &MemoryStore,
    crypto: &TestCrypto,
    ids: &[&str],
) -> HashMap<String, <TestCrypto as Crypto>::VerifyKey> {
    let mut keys = HashMap::new();
    for id in ids {
        if let Some(jwk) = block_on(first_public_key(store, id)).unwrap() {
            keys.insert((*id).to_owned(), block_on(crypto.import_verify_key(&jwk)).unwrap());
        }
    }
    keys
}

#[test]
fn signing_keys_are_created_once_and_found_again_by_every_device() {
    let (crypto, store) = (TestCrypto::new(), MemoryStore::new());
    let a = household(&crypto, A);
    block_on(ensure_signing_key(&store, &crypto, &a)).unwrap();
    let first = block_on(first_public_key(&store, A)).unwrap();
    assert!(first.is_some());
    block_on(ensure_signing_key(&store, &crypto, &a)).unwrap();
    assert_eq!(block_on(first_public_key(&store, A)).unwrap(), first);
    assert_eq!(store.versions(&public_key_path(A)).len(), 1);
}

#[test]
fn signing_keys_cannot_be_replaced_by_another_household() {
    let (crypto, store) = (TestCrypto::new(), MemoryStore::new());
    let (a, b) = (household(&crypto, A), household(&crypto, B));
    block_on(ensure_signing_key(&store, &crypto, &a)).unwrap();
    let genuine = block_on(first_public_key(&store, A)).unwrap();
    // B overwrites A's key file with its own key.
    block_on(ensure_signing_key(&store, &crypto, &b)).unwrap();
    let b_key_file = read(&store, &public_key_path(B)).text;
    overwrite(&store, &public_key_path(A), &b_key_file.replace(B, A));
    assert_eq!(block_on(first_public_key(&store, A)).unwrap(), genuine);
}

#[test]
fn signing_keys_refuse_a_household_whose_key_someone_else_stored_first() {
    let (crypto, store) = (TestCrypto::new(), MemoryStore::new());
    let a = household(&crypto, A);
    let impostor = setup(&crypto, A, "eine ganz andere passphrase").1;
    block_on(ensure_signing_key(&store, &crypto, &impostor)).unwrap();
    assert_eq!(block_on(ensure_signing_key(&store, &crypto, &a)).err(), Some(Error::KeyTaken));
}

#[test]
fn published_recipes_are_listed_for_all_households_and_can_be_imported() {
    let (crypto, store) = (TestCrypto::new(), MemoryStore::new());
    let a = household(&crypto, A);
    let meal = recipe_meal();
    let sign_key = block_on(ensure_signing_key(&store, &crypto, &a)).unwrap();
    block_on(publish_recipe(&store, &crypto, A, &sign_key, &meal, Some(PHOTO), None, PUBLISHED)).unwrap();

    let listing = block_on(list_recipes(&store, &crypto, &keys_of(&store, &crypto, &[A, B]))).unwrap();
    assert_eq!(listing.rejected, 0);
    assert_eq!(listing.recipes.len(), 1);
    let recipe = listing.recipes[0].public.recipe.clone();
    assert_eq!(
        (recipe.household_id.as_str(), recipe.name.as_str(), recipe.effort, &recipe.tags, recipe.recipe.as_str()),
        (A, meal.name.as_str(), meal.effort, &meal.tags, meal.recipe.as_str())
    );
    assert_eq!(recipe.photo_id, Some(content_photo_id(PHOTO)));
    assert_eq!(
        block_on(read_public_photo(&store, recipe.photo_id.as_deref().unwrap())).unwrap().as_deref(),
        Some(PHOTO)
    );

    let mut plan = test_plan();
    let meal_id = import_recipe(&mut plan, &recipe, false);
    let added = plan.meal(&meal_id).unwrap();
    let source = added.source.as_ref().unwrap();
    assert_eq!(
        (source.household_id.as_str(), source.recipe_id.as_str(), source.version),
        (A, recipe.recipe_id.as_str(), recipe.version)
    );
    assert!(validate_meal_plan_value(serde_json::to_value(&plan).unwrap()).is_ok());
    // Importing twice keeps one meal; a copy is a meal of its own without a source.
    let before = plan.clone();
    assert_eq!(import_recipe(&mut plan, &recipe, false), meal_id);
    assert_eq!(plan, before);
    let copy_id = import_recipe(&mut plan, &recipe, true);
    assert!(plan.meal(&copy_id).unwrap().source.is_none());
    detach_meal(&mut plan, &meal_id);
    assert!(plan.meal(&meal_id).unwrap().source.is_none());
}

#[test]
fn published_recipes_bring_imported_meals_up_to_date_but_never_back() {
    let (crypto, store) = (TestCrypto::new(), MemoryStore::new());
    let a = household(&crypto, A);
    let meal = recipe_meal();
    let sign_key = block_on(ensure_signing_key(&store, &crypto, &a)).unwrap();
    let first = block_on(publish_recipe(&store, &crypto, A, &sign_key, &meal, None, None, PUBLISHED)).unwrap();
    let mut plan = test_plan();
    plan.meals.clear();
    let meal_id = import_recipe(&mut plan, &first.public.recipe, false);
    for m in &mut plan.meals {
        m.frequency = mahlzeiten_core::Frequency::Rare;
    }

    let changed = Meal { recipe: "Neu: Kokosmilch dazu".into(), ..meal };
    let second = block_on(publish_recipe(
        &store,
        &crypto,
        A,
        &sign_key,
        &changed,
        None,
        Some(&first),
        "2026-12-15T10:00:00.000Z",
    ))
    .unwrap();
    assert_eq!(second.public.recipe.recipe_id, first.public.recipe.recipe_id);
    assert!(apply_recipe_updates(&mut plan, std::slice::from_ref(&second.public.recipe)));
    let after = plan.meal(&meal_id).unwrap();
    assert_eq!(after.recipe, "Neu: Kokosmilch dazu");
    assert_eq!(after.frequency, mahlzeiten_core::Frequency::Rare); // the household's own choice stays
    assert!(!apply_recipe_updates(&mut plan, std::slice::from_ref(&first.public.recipe)));
}

#[test]
fn published_recipes_changed_by_another_household_are_rejected() {
    let (crypto, store) = (TestCrypto::new(), MemoryStore::new());
    let (a, b) = (household(&crypto, A), household(&crypto, B));
    let meal = recipe_meal();
    let a_key = block_on(ensure_signing_key(&store, &crypto, &a)).unwrap();
    let b_key = block_on(ensure_signing_key(&store, &crypto, &b)).unwrap();
    let listed = block_on(publish_recipe(&store, &crypto, A, &a_key, &meal, None, None, PUBLISHED)).unwrap();
    let path = recipe_path(A, &listed.public.recipe.recipe_id);

    // Edited by hand: the signature no longer fits.
    overwrite(&store, &path, &read(&store, &path).text.replace("Zwiebeln", "Gift"));
    let listing = block_on(list_recipes(&store, &crypto, &keys_of(&store, &crypto, &[A, B]))).unwrap();
    assert_eq!((listing.recipes.len(), listing.rejected), (0, 1));

    // Signed by B, but placed as A's recipe.
    let as_a = Meal {
        published: Some(Publication { recipe_id: listed.public.recipe.recipe_id.clone(), photo_id: None }),
        ..meal
    };
    let forged = block_on(publish_recipe(&store, &crypto, B, &b_key, &as_a, None, None, PUBLISHED)).unwrap();
    let b_text = read(&store, &recipe_path(B, &forged.public.recipe.recipe_id)).text;
    overwrite(&store, &path, &b_text);
    let listing = block_on(list_recipes(&store, &crypto, &keys_of(&store, &crypto, &[A, B]))).unwrap();
    assert_eq!(listing.recipes.iter().map(|r| r.public.recipe.household_id.as_str()).collect::<Vec<_>>(), [B]);
    assert_eq!(listing.rejected, 1);
}

#[test]
fn published_recipes_of_households_without_a_known_key_are_not_listed() {
    let (crypto, store) = (TestCrypto::new(), MemoryStore::new());
    let a = household(&crypto, A);
    let key = block_on(ensure_signing_key(&store, &crypto, &a)).unwrap();
    block_on(publish_recipe(&store, &crypto, A, &key, &recipe_meal(), None, None, PUBLISHED)).unwrap();
    assert!(block_on(list_recipes(&store, &crypto, &keys_of(&store, &crypto, &[B]))).unwrap().recipes.is_empty());
}

#[test]
fn published_recipes_can_be_withdrawn() {
    let (crypto, store) = (TestCrypto::new(), MemoryStore::new());
    let a = household(&crypto, A);
    let key = block_on(ensure_signing_key(&store, &crypto, &a)).unwrap();
    let listed = block_on(publish_recipe(&store, &crypto, A, &key, &recipe_meal(), None, None, PUBLISHED)).unwrap();
    block_on(withdraw_recipe(&store, &listed)).unwrap();
    assert!(block_on(list_recipes(&store, &crypto, &keys_of(&store, &crypto, &[A]))).unwrap().recipes.is_empty());
}

#[test]
fn recipes_in_the_old_format_are_still_accepted_and_split_for_showing() {
    let (crypto, store) = (TestCrypto::new(), MemoryStore::new());
    let a = household(&crypto, A);
    block_on(ensure_signing_key(&store, &crypto, &a)).unwrap();
    // Sign a file in the old format (1) with A's key, as the app did before.
    let file: Value = serde_json::from_str(&read(&store, &signing_secret_path(A)).text).unwrap();
    let (iv, data) = (file["cipher"]["iv"].as_str().unwrap(), file["data"].as_str().unwrap());
    let secret =
        block_on(decrypt_text(&crypto, &a.key, iv, data, &format!("meal-plan-signing-secret:v1:{A}"))).unwrap();
    let key = block_on(crypto.import_sign_key(&serde_json::from_str(&secret).unwrap())).unwrap();
    let recipe = "Zutaten\n- Reis\n\nZubereitung\nKochen.";
    let (rid, version, tags, photo) = ("cccccccccccccccc", 5, Vec::<String>::new(), Value::Null);
    let signed = json!(["meal-plan-public-recipe", 1, A, rid, version, PUBLISHED, "Alt", "quick", tags, recipe, photo]);
    let signature = block_on(crypto.sign(&key, signed.to_string().as_bytes())).unwrap();
    let old = json!({
        "format": "meal-plan-public-recipe", "formatVersion": 1, "householdId": A, "recipeId": rid, "version": version,
        "publishedAt": PUBLISHED, "name": "Alt", "effort": "quick", "tags": tags, "recipe": recipe, "photoId": photo,
        "signature": bytes_to_base64(&signature),
    });
    overwrite(&store, &recipe_path(A, rid), &old.to_string());

    let listing = block_on(list_recipes(&store, &crypto, &keys_of(&store, &crypto, &[A]))).unwrap();
    assert_eq!(listing.rejected, 0);
    let r = &listing.recipes[0].public.recipe;
    assert_eq!((r.ingredients.as_str(), r.recipe.as_str()), ("- Reis", "Kochen."));
}

#[test]
fn recipes_are_published_with_ingredients_now() {
    let (crypto, store) = (TestCrypto::new(), MemoryStore::new());
    let a = household(&crypto, A);
    let key = block_on(ensure_signing_key(&store, &crypto, &a)).unwrap();
    let meal = Meal { ingredients: "1 Zwiebel".into(), ..recipe_meal() };
    let listed = block_on(publish_recipe(&store, &crypto, A, &key, &meal, None, None, PUBLISHED)).unwrap();
    let text: Value =
        serde_json::from_str(&read(&store, &recipe_path(A, &listed.public.recipe.recipe_id)).text).unwrap();
    assert_eq!((text["formatVersion"].as_u64(), text["ingredients"].as_str()), (Some(2), Some("1 Zwiebel")));
    let listing = block_on(list_recipes(&store, &crypto, &keys_of(&store, &crypto, &[A]))).unwrap();
    assert_eq!(listing.recipes[0].public.recipe.ingredients, "1 Zwiebel");
}

#[test]
fn public_photos_must_match_their_id() {
    let (crypto, store) = (TestCrypto::new(), MemoryStore::new());
    let a = household(&crypto, A);
    let key = block_on(ensure_signing_key(&store, &crypto, &a)).unwrap();
    let listed =
        block_on(publish_recipe(&store, &crypto, A, &key, &recipe_meal(), Some(PHOTO), None, PUBLISHED)).unwrap();
    let photo_id = listed.public.recipe.photo_id.unwrap();
    let path = public_photo_path(&photo_id);
    overwrite(&store, &path, &read(&store, &path).text.replace(PHOTO, "data:image/jpeg;base64,/9j/4AAQSkZJRgAA"));
    assert!(matches!(block_on(read_public_photo(&store, &photo_id)), Err(Error::InvalidPhoto(_))));
    assert_eq!(block_on(read_public_photo(&store, "0000000000000000")).unwrap(), None);
}

// Registry

fn entry(crypto: &TestCrypto) -> RegistryEntry {
    RegistryEntry { id: crypto.random_hex(8), label: "Familie A".into(), created_at: NOW.into() }
}

fn admin_keys(crypto: &TestCrypto) -> (<TestCrypto as Crypto>::SignKey, mahlzeiten_core::storage::crypto::PublicJwk) {
    let (private, public) = block_on(crypto.generate_signing_key()).unwrap();
    (block_on(crypto.import_sign_key(&private)).unwrap(), public)
}

#[test]
fn registry_signed_with_the_admin_key_is_accepted() {
    let crypto = TestCrypto::new();
    let entry = entry(&crypto);
    let (private, public) = admin_keys(&crypto);
    let text = block_on(sign_registry(&crypto, &private, std::slice::from_ref(&entry))).unwrap();
    let verify_key = block_on(crypto.import_verify_key(&public)).unwrap();
    assert_eq!(block_on(verify_registry(&crypto, &verify_key, &text)).unwrap(), [entry]);
    assert!(block_on(keys_match(&crypto, &private, &public)));
}

#[test]
fn registry_changed_without_the_admin_key_is_rejected() {
    let crypto = TestCrypto::new();
    let entry = entry(&crypto);
    let (private, public) = admin_keys(&crypto);
    let mut signed: Value =
        serde_json::from_str(&block_on(sign_registry(&crypto, &private, std::slice::from_ref(&entry))).unwrap())
            .unwrap();
    let intruder = RegistryEntry { id: crypto.random_hex(8), label: "Eindringling".into(), ..entry };
    signed["households"].as_array_mut().unwrap().push(serde_json::to_value(intruder).unwrap());
    let verify_key = block_on(crypto.import_verify_key(&public)).unwrap();
    assert!(matches!(
        block_on(verify_registry(&crypto, &verify_key, &signed.to_string())),
        Err(Error::InvalidRegistry(_))
    ));
}

#[test]
fn registry_signed_with_another_key_is_rejected() {
    let crypto = TestCrypto::new();
    let entry = entry(&crypto);
    let (_, admin) = admin_keys(&crypto);
    let (other, _) = admin_keys(&crypto);
    let text = block_on(sign_registry(&crypto, &other, &[entry])).unwrap();
    let verify_key = block_on(crypto.import_verify_key(&admin)).unwrap();
    assert!(matches!(block_on(verify_registry(&crypto, &verify_key, &text)), Err(Error::InvalidRegistry(_))));
    assert!(!block_on(keys_match(&crypto, &other, &admin)));
}

#[test]
fn household_ids_and_url_safe_invite_data() {
    let crypto = TestCrypto::new();
    let id = crypto.random_hex(8);
    assert!(id.len() == 16 && id.chars().all(|c| matches!(c, '0'..='9' | 'a'..='f')));
    let text = json!({ "h": id, "t": "github_pat_ÄÖ+/=" }).to_string();
    assert_eq!(from_base64_url(&to_base64_url(&text)).as_deref(), Some(text.as_str()));
    assert!(to_base64_url(&text).chars().all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-'));
}

#[test]
fn registry_falls_back_to_the_last_validly_signed_version_when_the_newest_is_forged() {
    let (crypto, store) = (TestCrypto::new(), MemoryStore::new());
    let entry = entry(&crypto);
    let (private, public) = admin_keys(&crypto);
    let key = block_on(crypto.import_verify_key(&public)).unwrap();
    let valid = block_on(sign_registry(&crypto, &private, std::slice::from_ref(&entry))).unwrap();
    let sha = overwrite(&store, REGISTRY_PATH, &valid);
    let loaded = block_on(load_registry(&store, &crypto, &key, None)).unwrap().unwrap();
    assert_eq!((loaded.households, loaded.tampered, loaded.sha), (vec![entry.clone()], false, sha));

    let mut forged: Value = serde_json::from_str(&valid).unwrap();
    let extra = RegistryEntry { id: crypto.random_hex(8), ..entry.clone() };
    forged["households"].as_array_mut().unwrap().push(serde_json::to_value(extra).unwrap());
    let forged_sha = overwrite(&store, REGISTRY_PATH, &forged.to_string());
    let loaded = block_on(load_registry(&store, &crypto, &key, None)).unwrap().unwrap();
    assert_eq!((loaded.households, loaded.tampered, loaded.sha), (vec![entry], true, forged_sha));
}

fn forge_many(count: usize) -> (TestCrypto, MemoryStore, <TestCrypto as Crypto>::VerifyKey, RegistryEntry, String) {
    let (crypto, store) = (TestCrypto::new(), MemoryStore::new());
    let entry = entry(&crypto);
    let (private, public) = admin_keys(&crypto);
    let key = block_on(crypto.import_verify_key(&public)).unwrap();
    let valid = block_on(sign_registry(&crypto, &private, std::slice::from_ref(&entry))).unwrap();
    overwrite(&store, REGISTRY_PATH, &valid);
    let mut forged: Value = serde_json::from_str(&valid).unwrap();
    forged["households"] = json!([]);
    for _ in 0..count {
        overwrite(&store, REGISTRY_PATH, &forged.to_string());
    }
    (crypto, store, key, entry, valid)
}

#[test]
fn registry_looks_further_back_than_one_page_of_history() {
    let (crypto, store, key, entry, _) = forge_many(150);
    let loaded = block_on(load_registry(&store, &crypto, &key, None)).unwrap().unwrap();
    assert_eq!((loaded.households, loaded.tampered), (vec![entry], true));
}

#[test]
fn registry_falls_back_to_the_registry_the_device_checked_before() {
    let (crypto, store, key, entry, valid) = forge_many(520);
    assert!(matches!(block_on(load_registry(&store, &crypto, &key, None)), Err(Error::InvalidRegistry(_))));
    let loaded = block_on(load_registry(&store, &crypto, &key, Some(&valid))).unwrap().unwrap();
    assert_eq!((loaded.households, loaded.tampered, loaded.text), (vec![entry], true, valid));
    let forged = block_on(load_registry(&store, &crypto, &key, Some("{\"forged\":true}")));
    assert!(matches!(forged, Err(Error::InvalidRegistry(_))));
}
