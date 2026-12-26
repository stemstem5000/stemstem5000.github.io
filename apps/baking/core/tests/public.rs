//! Published recipes: signing keys, publishing, taking over, updates, forgeries.

use std::collections::HashMap;

use backen_core::storage::crypto::new_kdf_params;
use backen_core::storage::photos::{PHOTOS, content_photo_id};
use backen_core::storage::public::{
    ListedRecipe, RecipeListing, RecipePhotos, ensure_signing_key, first_public_key, key_taken, list_recipes,
    public_files, public_key_path, publish_recipe, read_recipe, recipe_path, rename_author, withdraw_recipe,
};
use backen_core::storage::{Crypto, DataStore};
use backen_core::{
    Category, Publication, Recipe, RecipeBook, add_recipe, apply_recipe_updates, changed_since_published,
    create_example_book, detach_recipe, import_recipe, update_recipe, validate_book,
};
use spaces_core::testing::{TestCrypto, block_on};
use spaces_core::{MemoryStore, RemoteFile};

type Key = [u8; 32];
type Space = spaces_core::Space<Key>;

const A: &str = "aaaaaaaaaaaaaaaa";
const B: &str = "bbbbbbbbbbbbbbbb";
const PUBLISHED: &str = "2026-12-19T10:00:00.000Z";
const PHOTO: &str = "data:image/jpeg;base64,/9j/4AAQSkZJRg==";

fn space(crypto: &TestCrypto, id: &str, passphrase: &str) -> Space {
    let key = block_on(crypto.derive_key(passphrase, &new_kdf_params(crypto, 1000))).unwrap();
    Space { id: id.into(), key }
}

fn book_space(crypto: &TestCrypto, id: &str) -> Space {
    space(crypto, id, &format!("passphrase von {id}"))
}

fn read(store: &impl DataStore, path: &str) -> RemoteFile {
    block_on(store.read(path)).unwrap().unwrap()
}

/// Writes text as the newest version, like someone with a token.
fn overwrite(store: &MemoryStore, path: &str, text: &str) {
    let sha = block_on(store.read(path)).unwrap().map(|f| f.sha);
    block_on(store.write(path, text, sha.as_deref(), "")).unwrap();
}

fn zopf() -> Recipe {
    create_example_book().recipes[0].clone()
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
fn signing_keys_are_created_once_and_cannot_be_taken_over() {
    let (crypto, store) = (TestCrypto::new(), MemoryStore::new());
    let a = book_space(&crypto, A);
    block_on(ensure_signing_key(&store, &crypto, &a)).unwrap();
    let first = block_on(first_public_key(&store, A)).unwrap();
    block_on(ensure_signing_key(&store, &crypto, &a)).unwrap();
    assert_eq!(block_on(first_public_key(&store, A)).unwrap(), first);
    assert_eq!(store.versions(&public_key_path(A)).len(), 1);
    assert_eq!(block_on(public_files(&store)).unwrap().publishers, [A]);

    // Someone else with the same id but another key does not get in.
    let impostor = space(&crypto, A, "eine ganz andere passphrase");
    let store2 = MemoryStore::new();
    block_on(ensure_signing_key(&store2, &crypto, &impostor)).unwrap();
    assert_eq!(block_on(ensure_signing_key(&store2, &crypto, &a)).err(), Some(key_taken()));
}

#[test]
fn published_recipes_are_listed_and_can_be_taken_over() {
    let (crypto, store) = (TestCrypto::new(), MemoryStore::new());
    let a = book_space(&crypto, A);
    let recipe = zopf();
    let sign_key = block_on(ensure_signing_key(&store, &crypto, &a)).unwrap();
    block_on(publish_recipe(&store, &crypto, A, &sign_key, &recipe, &with_photo(), None, "Omas Rezepte", PUBLISHED))
        .unwrap();

    let listing = block_on(list_all(&store, &crypto, &keys_of(&store, &crypto, &[A, B]))).unwrap();
    assert_eq!((listing.recipes.len(), listing.rejected), (1, 0));
    let public = &listing.recipes[0].public;
    assert_eq!(public.author, "Omas Rezepte");
    let shared = public.recipe.clone();
    assert_eq!(
        (shared.name.as_str(), shared.category, shared.yields.as_str(), shared.oven.as_str()),
        (recipe.name.as_str(), recipe.category, recipe.yields.as_str(), recipe.oven.as_str())
    );
    assert_eq!(shared.ingredients, recipe.ingredients);
    assert_eq!(shared.photo_id, Some(content_photo_id(PHOTO)));
    let public = read(&store, &format!("public/photos/{}.json", content_photo_id(PHOTO))).text;
    let id = content_photo_id(PHOTO);
    assert_eq!(
        public,
        format!(
            "{{\"format\":\"baking-public-photo\",\"formatVersion\":1,\"photoId\":\"{id}\",\"dataUrl\":\"{PHOTO}\"}}\n"
        )
    );
    assert_eq!(
        block_on(PHOTOS.read_public(&store, shared.photo_id.as_deref().unwrap())).unwrap().as_deref(),
        Some(PHOTO)
    );

    let mut book = RecipeBook::default();
    add_recipe(&mut book, "Brownies", Category::Cake);
    let id = import_recipe(&mut book, &shared, false);
    let source = book.recipe(&id).unwrap().source.clone().unwrap();
    assert_eq!((source.space_id.as_str(), source.version), (A, shared.version));
    assert!(validate_book(&book).is_ok());
    // Taking it over twice keeps one; a copy is a recipe of its own without a source.
    let before = book.clone();
    assert_eq!(import_recipe(&mut book, &shared, false), id);
    assert_eq!(book, before);
    let copy = import_recipe(&mut book, &shared, true);
    assert!(book.recipe(&copy).unwrap().source.is_none());
    // The star is what keeps it here: without it the recipe is only hidden, with it all is back.
    assert!(book.recipe(&id).unwrap().is_favorite() && !book.recipe(&copy).unwrap().is_favorite());
    update_recipe(&mut book, &id, |r| {
        r.note = "Mit Nüssen".into();
        r.set_favorite(false);
    });
    assert!(!book.recipe(&id).unwrap().is_favorite());
    assert_eq!(import_recipe(&mut book, &shared, false), id);
    assert!(book.recipe(&id).unwrap().is_favorite() && book.recipe(&id).unwrap().note == "Mit Nüssen");
    // An own copy of it keeps the star.
    detach_recipe(&mut book, &id);
    assert!(book.recipe(&id).unwrap().source.is_none() && book.recipe(&id).unwrap().is_favorite());
}

#[test]
fn taken_over_recipes_follow_new_versions_but_keep_their_own_notes() {
    let (crypto, store) = (TestCrypto::new(), MemoryStore::new());
    let a = book_space(&crypto, A);
    let recipe = zopf();
    let key = block_on(ensure_signing_key(&store, &crypto, &a)).unwrap();
    let first =
        block_on(publish_recipe(&store, &crypto, A, &key, &recipe, &RecipePhotos::default(), None, "A", PUBLISHED))
            .unwrap();
    let mut book = RecipeBook::default();
    let id = import_recipe(&mut book, &first.public.recipe, false);
    update_recipe(&mut book, &id, |r| {
        r.favorite = true;
        r.note = "Mit Dinkelmehl".into();
    });

    let changed = Recipe { oven: "190 °C Umluft, 35 Min.".into(), ..recipe };
    let second = block_on(publish_recipe(
        &store,
        &crypto,
        A,
        &key,
        &changed,
        &RecipePhotos::default(),
        Some(&first),
        "A",
        "2026-12-20T10:00:00.000Z",
    ))
    .unwrap();
    assert_eq!(second.public.recipe.recipe_id, first.public.recipe.recipe_id);
    assert!(apply_recipe_updates(&mut book, std::slice::from_ref(&second.public.recipe)));
    let after = book.recipe(&id).unwrap();
    assert_eq!(after.oven, "190 °C Umluft, 35 Min.");
    assert!(after.favorite);
    assert_eq!(after.note, "Mit Dinkelmehl");
    assert!(!apply_recipe_updates(&mut book, std::slice::from_ref(&first.public.recipe)));
}

#[test]
fn forged_or_edited_recipes_are_rejected() {
    let (crypto, store) = (TestCrypto::new(), MemoryStore::new());
    let (a, b) = (book_space(&crypto, A), book_space(&crypto, B));
    let recipe = zopf();
    let a_key = block_on(ensure_signing_key(&store, &crypto, &a)).unwrap();
    let b_key = block_on(ensure_signing_key(&store, &crypto, &b)).unwrap();
    let listed =
        block_on(publish_recipe(&store, &crypto, A, &a_key, &recipe, &RecipePhotos::default(), None, "A", PUBLISHED))
            .unwrap();
    let path = recipe_path(A, &listed.public.recipe.recipe_id);

    // Read by itself, for the shopping list.
    let id = listed.public.recipe.recipe_id.as_str();
    let read_one = |id: &str| block_on(read_recipe(&store, &crypto, A, id));
    assert_eq!(read_one(id).unwrap().unwrap(), listed.public);
    assert_eq!(read_one("00000000000000ff").unwrap(), None);

    overwrite(&store, &path, &read(&store, &path).text.replace("Zopfmehl", "Sand"));
    assert!(read_one(id).is_err());
    let listing = block_on(list_all(&store, &crypto, &keys_of(&store, &crypto, &[A, B]))).unwrap();
    assert_eq!((listing.recipes.len(), listing.rejected), (0, 1));

    // Signed by B, but placed as A's recipe.
    let as_a = Recipe {
        published: Some(Publication {
            recipe_id: listed.public.recipe.recipe_id.clone(),
            photo_id: None,
            ..Default::default()
        }),
        ..recipe
    };
    let forged =
        block_on(publish_recipe(&store, &crypto, B, &b_key, &as_a, &RecipePhotos::default(), None, "B", PUBLISHED))
            .unwrap();
    overwrite(&store, &path, &read(&store, &recipe_path(B, &forged.public.recipe.recipe_id)).text);
    let listing = block_on(list_all(&store, &crypto, &keys_of(&store, &crypto, &[A, B]))).unwrap();
    assert_eq!(listing.recipes.iter().map(|r| r.public.recipe.space_id.as_str()).collect::<Vec<_>>(), [B]);
    assert_eq!(listing.rejected, 1);
}

#[test]
fn recipes_can_be_renamed_and_withdrawn() {
    let (crypto, store) = (TestCrypto::new(), MemoryStore::new());
    let a = book_space(&crypto, A);
    let key = block_on(ensure_signing_key(&store, &crypto, &a)).unwrap();
    let listed =
        block_on(publish_recipe(&store, &crypto, A, &key, &zopf(), &RecipePhotos::default(), None, "Alt", PUBLISHED))
            .unwrap();
    let renamed = block_on(rename_author(&store, &crypto, &key, &listed, "Neu", "2026-12-20T10:00:00.000Z")).unwrap();
    let listing = block_on(list_all(&store, &crypto, &keys_of(&store, &crypto, &[A]))).unwrap();
    assert_eq!(listing.recipes[0].public.author, "Neu");
    block_on(withdraw_recipe(&store, &renamed)).unwrap();
    assert!(block_on(list_all(&store, &crypto, &keys_of(&store, &crypto, &[A]))).unwrap().recipes.is_empty());
}

#[test]
fn a_changed_recipe_is_noticed() {
    let (crypto, store) = (TestCrypto::new(), MemoryStore::new());
    let a = book_space(&crypto, A);
    let key = block_on(ensure_signing_key(&store, &crypto, &a)).unwrap();
    let recipe = zopf();
    let listed =
        block_on(publish_recipe(&store, &crypto, A, &key, &recipe, &RecipePhotos::default(), None, "A", PUBLISHED))
            .unwrap();
    let published = Recipe {
        published: Some(Publication {
            recipe_id: listed.public.recipe.recipe_id.clone(),
            photo_id: None,
            ..Default::default()
        }),
        ..recipe
    };
    assert!(!changed_since_published(&published, &listed.public.recipe));
    let changed = Recipe { favorite: true, last_baked: Some("2026-12-19".into()), ..published.clone() };
    assert!(!changed_since_published(&changed, &listed.public.recipe)); // own marks are not published
    let changed = Recipe { yields: "2 Zöpfe".into(), ..published };
    assert!(changed_since_published(&changed, &listed.public.recipe));
}

fn with_photo() -> RecipePhotos {
    RecipePhotos { main: Some(PHOTO.into()), ..Default::default() }
}

#[test]
fn photos_of_pages_are_published_and_signed() {
    let (crypto, store) = (TestCrypto::new(), MemoryStore::new());
    let a = book_space(&crypto, A);
    let key = block_on(ensure_signing_key(&store, &crypto, &a)).unwrap();
    let page = "data:image/jpeg;base64,/9j/4BBQSkZJRg==";
    let mut meal = zopf();
    meal.ingredient_photos = vec!["1111111111111111".into()];
    meal.recipe_photos = vec!["2222222222222222".into(), "3333333333333333".into()];
    let photos = RecipePhotos { main: None, ingredients: vec![PHOTO.into()], recipe: vec![page.into(), PHOTO.into()] };
    let listed = block_on(publish_recipe(&store, &crypto, A, &key, &meal, &photos, None, "WG", PUBLISHED)).unwrap();
    let keys = keys_of(&store, &crypto, &[A]);
    let shared = block_on(list_all(&store, &crypto, &keys)).unwrap().recipes[0].public.recipe.clone();
    assert_eq!(shared.ingredient_photos, [content_photo_id(PHOTO)]);
    assert_eq!(shared.recipe_photos, [content_photo_id(page), content_photo_id(PHOTO)]);
    assert_eq!(block_on(PHOTOS.read_public(&store, &shared.recipe_photos[0])).unwrap().as_deref(), Some(page));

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
    let version = |text: &str| serde_json::from_str::<serde_json::Value>(text).unwrap()["formatVersion"].as_u64();
    assert_eq!(version(&read(&store, &path).text), Some(2));
    let plain = zopf();
    let other =
        block_on(publish_recipe(&store, &crypto, A, &key, &plain, &RecipePhotos::default(), None, "WG", PUBLISHED))
            .unwrap();
    assert_eq!(version(&read(&store, &recipe_path(A, &other.public.recipe.recipe_id)).text), Some(1));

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
    let a = book_space(&crypto, A);
    let key = block_on(ensure_signing_key(&store, &crypto, &a)).unwrap();
    let publish = |previous: Option<&ListedRecipe>, now: &str| {
        let photos = RecipePhotos::default();
        block_on(publish_recipe(&store, &crypto, A, &key, &zopf(), &photos, previous, "A", now)).unwrap()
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

    // Withdrawn ones are gone, and without its key nothing of a book is listed, known or not.
    block_on(withdraw_recipe(&store, &first)).unwrap();
    let files = block_on(public_files(&store)).unwrap();
    assert_eq!(block_on(list_recipes(&store, &crypto, &files, &keys, &known)).unwrap().recipes.len(), 2);
    let none = std::collections::HashMap::new();
    assert!(block_on(list_recipes(&store, &crypto, &files, &none, &known)).unwrap().recipes.is_empty());
}
