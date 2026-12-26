//! Ported from the Vitest storage tests (householdSync, photos, planDocument, publicRecipes, registry).

mod common;

use std::collections::HashMap;

use common::{MONDAY, TestCrypto, block_on, test_plan};
use mahlzeiten_core::storage::crypto::{decrypt_text, new_kdf_params};
use mahlzeiten_core::storage::encoding::bytes_to_base64;
use mahlzeiten_core::storage::household::{create_space, load_space, save_space, space_path};
use mahlzeiten_core::storage::photos::{
    decrypt_photo, encrypt_photo, photo_path, read_shared_photo, write_shared_photo,
};
use mahlzeiten_core::storage::plan_document::{
    MAX_REVISIONS, Photos, append_revision, create_document, is_changed_elsewhere, latest_revision, parse_document,
    referenced_photo_ids, restore_revision, serialize_document,
};
use mahlzeiten_core::storage::public_recipes::key_taken;
use mahlzeiten_core::storage::public_recipes::{
    ListedRecipe, RecipeListing, RecipePhotos, content_photo_id, ensure_signing_key, first_public_key, list_recipes,
    public_files, public_key_path, public_photo_path, publish_recipe, read_public_photo, read_recipe, recipe_path,
    rename_author, signing_secret_path, withdraw_recipe,
};
use mahlzeiten_core::storage::{Crypto, DataStore, Error, KdfParams, MemoryStore, RemoteFile};
use mahlzeiten_core::{
    Category, EntryContent, Meal, Publication, add_meal, apply_recipe_updates, changed_since_published, detach_meal,
    import_recipe, set_entry, update_meal, validate_meal_plan_value,
};
use serde_json::{Value, json};

const NOW: &str = "2026-12-13T10:00:00.000Z";
const ID: &str = "0123456789abcdef";
type Key = [u8; 32];
type Household = spaces_core::Space<Key>;

/// Few iterations keep the tests fast; the app uses 600 000.
fn setup(crypto: &TestCrypto, id: &str, passphrase: &str) -> (KdfParams, Household) {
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

// A household's plan in the data repository (the rest is tested in spaces-core)

#[test]
fn merges_changes_to_the_plan_made_on_two_devices_at_the_same_time() {
    let (crypto, store) = (TestCrypto::new(), MemoryStore::new());
    let (kdf, household) = setup(&crypto, ID, "geheim");
    let base = block_on(create_space(&store, &crypto, &household, &kdf, "WG", test_plan(), NOW)).unwrap();
    assert!(!read(&store, &space_path(ID)).text.contains("Lasagne"));

    // Device A plans Monday and saves first.
    let mut plan_a = base.document.clone();
    set_entry(&mut plan_a, MONDAY, "slot-2", Some(EntryContent::Meal("meal-1".into())), false);
    block_on(save_space(&store, &crypto, &household, &base, "WG", plan_a, None, NOW)).unwrap();

    // Device B, still on the old state, adds a meal and renames another.
    let mut plan_b = base.document.clone();
    add_meal(&mut plan_b, "Suppe");
    update_meal(&mut plan_b, "meal-2", |m| m.name = "Thai-Curry".into());
    let result = block_on(save_space(&store, &crypto, &household, &base, "WG", plan_b, None, NOW)).unwrap();

    assert!(result.merged);
    let latest =
        block_on(load_space::<_, mahlzeiten_core::MealPlan>(&store, &crypto, &household, 0)).unwrap().unwrap().document;
    assert_eq!(latest.entries.len(), 1);
    assert!(latest.meals.iter().any(|m| m.name == "Suppe"));
    assert_eq!(latest.meal("meal-2").unwrap().name, "Thai-Curry");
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
    let text = read(&store, &photo_path(ID, &id)).text;
    assert!(!text.contains("/9j/"));
    let start =
        format!(r#"{{"format":"meal-plan-photo","formatVersion":1,"householdId":"{ID}","photoId":"{id}","cipher""#);
    assert!(text.starts_with(&start) && text.ends_with("}\n"), "{text}");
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
    assert!(matches!(block_on(decrypt_photo(&crypto, &key, ID, other, &text)), Err(Error::InvalidContent(_))));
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

fn household(crypto: &TestCrypto, id: &str) -> Household {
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
    assert_eq!(block_on(ensure_signing_key(&store, &crypto, &a)).err(), Some(key_taken()));
}

#[test]
fn published_recipes_are_listed_for_all_households_and_can_be_imported() {
    let (crypto, store) = (TestCrypto::new(), MemoryStore::new());
    let a = household(&crypto, A);
    let meal = recipe_meal();
    let sign_key = block_on(ensure_signing_key(&store, &crypto, &a)).unwrap();
    block_on(publish_recipe(&store, &crypto, A, &sign_key, &meal, &with_photo(), None, "WG", PUBLISHED)).unwrap();

    let listing = block_on(list_all(&store, &crypto, &keys_of(&store, &crypto, &[A, B]))).unwrap();
    assert_eq!(listing.rejected, 0);
    assert_eq!(listing.recipes.len(), 1);
    // Read by itself, for the shopping list.
    let id = listing.recipes[0].public.recipe.recipe_id.as_str();
    assert_eq!(block_on(read_recipe(&store, &crypto, A, id)).unwrap().as_ref(), Some(&listing.recipes[0].public));
    assert!(block_on(read_recipe(&store, &crypto, B, id)).unwrap().is_none());
    let recipe = listing.recipes[0].public.recipe.clone();
    assert_eq!(
        (recipe.household_id.as_str(), recipe.name.as_str(), recipe.effort, &recipe.tags, recipe.recipe.as_str()),
        (A, meal.name.as_str(), meal.effort, &meal.tags, meal.recipe.as_str())
    );
    assert_eq!(recipe.photo_id, Some(content_photo_id(PHOTO)));
    let public = read(&store, &format!("public/photos/{}.json", content_photo_id(PHOTO))).text;
    let id = content_photo_id(PHOTO);
    assert_eq!(
        public,
        format!(
            "{{\"format\":\"meal-plan-public-photo\",\"formatVersion\":1,\"photoId\":\"{id}\",\"dataUrl\":\"{PHOTO}\"}}\n"
        )
    );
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
    let first =
        block_on(publish_recipe(&store, &crypto, A, &sign_key, &meal, &RecipePhotos::default(), None, "WG", PUBLISHED))
            .unwrap();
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
        &RecipePhotos::default(),
        Some(&first),
        "WG",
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
    let listed =
        block_on(publish_recipe(&store, &crypto, A, &a_key, &meal, &RecipePhotos::default(), None, "WG", PUBLISHED))
            .unwrap();
    let path = recipe_path(A, &listed.public.recipe.recipe_id);

    // Edited by hand: the signature no longer fits.
    overwrite(&store, &path, &read(&store, &path).text.replace("Zwiebeln", "Gift"));
    let listing = block_on(list_all(&store, &crypto, &keys_of(&store, &crypto, &[A, B]))).unwrap();
    assert_eq!((listing.recipes.len(), listing.rejected), (0, 1));

    // Signed by B, but placed as A's recipe.
    let as_a = Meal {
        published: Some(Publication {
            recipe_id: listed.public.recipe.recipe_id.clone(),
            photo_id: None,
            ..Default::default()
        }),
        ..meal
    };
    let forged =
        block_on(publish_recipe(&store, &crypto, B, &b_key, &as_a, &RecipePhotos::default(), None, "WG", PUBLISHED))
            .unwrap();
    let b_text = read(&store, &recipe_path(B, &forged.public.recipe.recipe_id)).text;
    overwrite(&store, &path, &b_text);
    let listing = block_on(list_all(&store, &crypto, &keys_of(&store, &crypto, &[A, B]))).unwrap();
    assert_eq!(listing.recipes.iter().map(|r| r.public.recipe.household_id.as_str()).collect::<Vec<_>>(), [B]);
    assert_eq!(listing.rejected, 1);
}

#[test]
fn published_recipes_of_households_without_a_known_key_are_not_listed() {
    let (crypto, store) = (TestCrypto::new(), MemoryStore::new());
    let a = household(&crypto, A);
    let key = block_on(ensure_signing_key(&store, &crypto, &a)).unwrap();
    block_on(publish_recipe(&store, &crypto, A, &key, &recipe_meal(), &RecipePhotos::default(), None, "WG", PUBLISHED))
        .unwrap();
    assert!(block_on(list_all(&store, &crypto, &keys_of(&store, &crypto, &[B]))).unwrap().recipes.is_empty());
}

#[test]
fn published_recipes_can_be_withdrawn() {
    let (crypto, store) = (TestCrypto::new(), MemoryStore::new());
    let a = household(&crypto, A);
    let key = block_on(ensure_signing_key(&store, &crypto, &a)).unwrap();
    let listed = block_on(publish_recipe(
        &store,
        &crypto,
        A,
        &key,
        &recipe_meal(),
        &RecipePhotos::default(),
        None,
        "WG",
        PUBLISHED,
    ))
    .unwrap();
    block_on(withdraw_recipe(&store, &listed)).unwrap();
    assert!(block_on(list_all(&store, &crypto, &keys_of(&store, &crypto, &[A]))).unwrap().recipes.is_empty());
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

    let listing = block_on(list_all(&store, &crypto, &keys_of(&store, &crypto, &[A]))).unwrap();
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
    let listed =
        block_on(publish_recipe(&store, &crypto, A, &key, &meal, &RecipePhotos::default(), None, "WG", PUBLISHED))
            .unwrap();
    let text: Value =
        serde_json::from_str(&read(&store, &recipe_path(A, &listed.public.recipe.recipe_id)).text).unwrap();
    assert_eq!((text["formatVersion"].as_u64(), text["ingredients"].as_str()), (Some(3), Some("1 Zwiebel")));
    let listing = block_on(list_all(&store, &crypto, &keys_of(&store, &crypto, &[A]))).unwrap();
    assert_eq!(listing.recipes[0].public.recipe.ingredients, "1 Zwiebel");
}

#[test]
fn public_photos_must_match_their_id() {
    let (crypto, store) = (TestCrypto::new(), MemoryStore::new());
    let a = household(&crypto, A);
    let key = block_on(ensure_signing_key(&store, &crypto, &a)).unwrap();
    let listed =
        block_on(publish_recipe(&store, &crypto, A, &key, &recipe_meal(), &with_photo(), None, "WG", PUBLISHED))
            .unwrap();
    let photo_id = listed.public.recipe.photo_id.unwrap();
    let path = public_photo_path(&photo_id);
    overwrite(&store, &path, &read(&store, &path).text.replace(PHOTO, "data:image/jpeg;base64,/9j/4AAQSkZJRgAA"));
    assert!(matches!(block_on(read_public_photo(&store, &photo_id)), Err(Error::InvalidContent(_))));
    assert_eq!(block_on(read_public_photo(&store, "0000000000000000")).unwrap(), None);
}

// Publishing

#[test]
fn every_household_with_a_public_key_publishes() {
    let store = MemoryStore::new();
    for path in [
        "public/keys/0123456789abcdef.json",
        "public/keys/fedcba9876543210.json",
        "public/keys/notes.txt",
        "public/keys/nicht-hex.json",
    ] {
        block_on(store.write(path, "{}", None, "")).unwrap();
    }
    let mut ids = block_on(public_files(&store)).unwrap().publishers;
    ids.sort();
    assert_eq!(ids, ["0123456789abcdef", "fedcba9876543210"]);
}

#[test]
fn published_recipes_carry_the_signed_household_name() {
    let (crypto, store) = (TestCrypto::new(), MemoryStore::new());
    let a = household(&crypto, A);
    let key = block_on(ensure_signing_key(&store, &crypto, &a)).unwrap();
    let listed = block_on(publish_recipe(
        &store,
        &crypto,
        A,
        &key,
        &recipe_meal(),
        &RecipePhotos::default(),
        None,
        " Hohlstrasse ",
        PUBLISHED,
    ))
    .unwrap();
    let keys = keys_of(&store, &crypto, &[A]);
    let listing = block_on(list_all(&store, &crypto, &keys)).unwrap();
    assert_eq!(listing.recipes[0].public.author, "Hohlstrasse");

    // Someone changes the name by hand: the signature no longer fits.
    let path = recipe_path(A, &listed.public.recipe.recipe_id);
    overwrite(&store, &path, &read(&store, &path).text.replace("Hohlstrasse", "Andere"));
    let listing = block_on(list_all(&store, &crypto, &keys)).unwrap();
    assert_eq!((listing.recipes.len(), listing.rejected), (0, 1));
}

#[test]
fn a_renamed_household_publishes_its_recipes_under_the_new_name() {
    let (crypto, store) = (TestCrypto::new(), MemoryStore::new());
    let a = household(&crypto, A);
    let key = block_on(ensure_signing_key(&store, &crypto, &a)).unwrap();
    let listed = block_on(publish_recipe(
        &store,
        &crypto,
        A,
        &key,
        &recipe_meal(),
        &RecipePhotos::default(),
        None,
        "WG",
        PUBLISHED,
    ))
    .unwrap();
    let renamed =
        block_on(rename_author(&store, &crypto, &key, &listed, "WG Bern", "2026-12-15T10:00:00.000Z")).unwrap();
    assert!(renamed.public.recipe.version > listed.public.recipe.version);
    let listing = block_on(list_all(&store, &crypto, &keys_of(&store, &crypto, &[A]))).unwrap();
    assert_eq!(listing.recipes.len(), 1);
    assert_eq!(listing.recipes[0].public.author, "WG Bern");
    assert_eq!(listing.recipes[0].public.recipe.name, listed.public.recipe.name);
}

#[test]
fn a_category_chosen_by_hand_is_published_and_signed() {
    let (crypto, store) = (TestCrypto::new(), MemoryStore::new());
    let a = household(&crypto, A);
    let key = block_on(ensure_signing_key(&store, &crypto, &a)).unwrap();
    let meal = Meal { category: Some(Category::Soup), ..recipe_meal() };
    let listed =
        block_on(publish_recipe(&store, &crypto, A, &key, &meal, &RecipePhotos::default(), None, "WG", PUBLISHED))
            .unwrap();
    let keys = keys_of(&store, &crypto, &[A]);
    let recipe = block_on(list_all(&store, &crypto, &keys)).unwrap().recipes[0].public.recipe.clone();
    assert_eq!(recipe.category, Some(Category::Soup));
    let mut plan = test_plan();
    let id = import_recipe(&mut plan, &recipe, false);
    assert_eq!(plan.meal(&id).unwrap().shown_category(), Category::Soup);

    // Someone else changes the category: the signature no longer fits.
    let path = recipe_path(A, &listed.public.recipe.recipe_id);
    let text = read(&store, &path).text;
    assert!(text.contains("\"soup\""));
    overwrite(&store, &path, &text.replace("\"soup\"", "\"fish\""));
    let listing = block_on(list_all(&store, &crypto, &keys)).unwrap();
    assert_eq!((listing.recipes.len(), listing.rejected), (0, 1));
}

fn with_photo() -> RecipePhotos {
    RecipePhotos { main: Some(PHOTO.into()), ..Default::default() }
}

#[test]
fn photos_of_pages_are_published_and_signed() {
    let (crypto, store) = (TestCrypto::new(), MemoryStore::new());
    let a = household(&crypto, A);
    let key = block_on(ensure_signing_key(&store, &crypto, &a)).unwrap();
    let page = "data:image/jpeg;base64,/9j/4BBQSkZJRg==";
    let mut meal = recipe_meal();
    meal.ingredient_photos = vec!["1111111111111111".into()];
    meal.recipe_photos = vec!["2222222222222222".into(), "3333333333333333".into()];
    let photos = RecipePhotos { main: None, ingredients: vec![PHOTO.into()], recipe: vec![page.into(), PHOTO.into()] };
    let listed = block_on(publish_recipe(&store, &crypto, A, &key, &meal, &photos, None, "WG", PUBLISHED)).unwrap();
    let keys = keys_of(&store, &crypto, &[A]);
    let shared = block_on(list_all(&store, &crypto, &keys)).unwrap().recipes[0].public.recipe.clone();
    assert_eq!(shared.ingredient_photos, [content_photo_id(PHOTO)]);
    assert_eq!(shared.recipe_photos, [content_photo_id(page), content_photo_id(PHOTO)]);
    assert_eq!(block_on(read_public_photo(&store, &shared.recipe_photos[0])).unwrap().as_deref(), Some(page));

    // The own ids are remembered, so only a new photo counts as a change.
    meal.published = Some(Publication {
        recipe_id: shared.recipe_id.clone(),
        photo_id: None,
        ingredient_photos: meal.ingredient_photos.clone(),
        recipe_photos: meal.recipe_photos.clone(),
    });
    assert!(!changed_since_published(&meal, &shared));
    meal.recipe_photos.pop();
    assert!(changed_since_published(&meal, &shared));

    // Files without such photos keep the format older app versions read.
    let path = recipe_path(A, &listed.public.recipe.recipe_id);
    let version = |text: &str| serde_json::from_str::<Value>(text).unwrap()["formatVersion"].as_u64();
    assert_eq!(version(&read(&store, &path).text), Some(5));
    let plain = recipe_meal();
    let other =
        block_on(publish_recipe(&store, &crypto, A, &key, &plain, &RecipePhotos::default(), None, "WG", PUBLISHED))
            .unwrap();
    assert_eq!(version(&read(&store, &recipe_path(A, &other.public.recipe.recipe_id)).text), Some(3));

    // Someone else swaps a photo: the signature no longer fits.
    let text = read(&store, &path).text.replace(&content_photo_id(page), "4444444444444444");
    overwrite(&store, &path, &text);
    assert_eq!(block_on(list_all(&store, &crypto, &keys)).unwrap().rejected, 1);
}

/// The published recipes, as a device sees them that has none yet.
async fn list_all(
    store: &MemoryStore,
    crypto: &TestCrypto,
    keys: &std::collections::HashMap<String, <TestCrypto as Crypto>::VerifyKey>,
) -> Result<RecipeListing, spaces_core::Error> {
    list_recipes(store, crypto, &public_files(store).await?, keys, &[]).await
}

#[test]
fn only_new_and_changed_recipes_are_read_again() {
    let (crypto, store) = (TestCrypto::new(), MemoryStore::new());
    let a = household(&crypto, A);
    let key = block_on(ensure_signing_key(&store, &crypto, &a)).unwrap();
    let publish = |previous: Option<&ListedRecipe>, now: &str| {
        let photos = RecipePhotos::default();
        block_on(publish_recipe(&store, &crypto, A, &key, &recipe_meal(), &photos, previous, "A", now)).unwrap()
    };
    let (first, second) = (publish(None, PUBLISHED), publish(None, PUBLISHED));
    let keys = keys_of(&store, &crypto, &[A]);
    // Marked, to tell what the device had from what was read.
    let mut known = block_on(list_all(&store, &crypto, &keys)).unwrap().recipes;
    known.iter_mut().for_each(|k| k.public.author = "vom Gerät".into());

    publish(Some(&second), "2026-12-20T10:00:00.000Z");
    let third = publish(None, PUBLISHED);
    let files = block_on(public_files(&store)).unwrap();
    let listing = block_on(list_recipes(&store, &crypto, &files, &keys, &known)).unwrap();
    let author = |of: &ListedRecipe| {
        let id = &of.public.recipe.recipe_id;
        listing.recipes.iter().find(|r| r.public.recipe.recipe_id == *id).map(|r| r.public.author.as_str())
    };
    assert_eq!(listing.recipes.len(), 3);
    assert_eq!((author(&first), author(&second), author(&third)), (Some("vom Gerät"), Some("A"), Some("A")));

    // Withdrawn ones are gone, and without its key nothing of a household is listed, known or not.
    block_on(withdraw_recipe(&store, &first)).unwrap();
    let files = block_on(public_files(&store)).unwrap();
    assert_eq!(block_on(list_recipes(&store, &crypto, &files, &keys, &known)).unwrap().recipes.len(), 2);
    let none = std::collections::HashMap::new();
    assert!(block_on(list_recipes(&store, &crypto, &files, &none, &known)).unwrap().recipes.is_empty());
}

#[test]
fn a_meal_saved_already_keeps_its_id_when_an_older_one_joins_it() {
    use spaces_core::space::merge_edits;
    let base = test_plan();
    let with = |name: &str| {
        let mut plan = base.clone();
        let mut meal = plan.meals[0].clone();
        (meal.id, meal.name) = ("meal-999".into(), name.into());
        plan.meals.push(meal);
        plan
    };
    let (store, crypto) = (MemoryStore::new(), TestCrypto::new());
    let (kdf, space) = setup(&crypto, ID, "x");
    let saved = block_on(create_space(&store, &crypto, &space, &kdf, "N", with("Gespeichert"), NOW)).unwrap();
    for edited_at in ["2020-01-01", "2030-01-01"] {
        let merged = merge_edits(&base, &with("Neu"), edited_at, &saved);
        assert_eq!(merged.meal("meal-999").unwrap().name, "Gespeichert");
        assert_eq!(merged.meals.iter().filter(|m| m.name == "Neu").count(), 1);
    }
}
