//! Published recipes: signing keys, publishing, taking over, updates, forgeries.

use std::collections::HashMap;

use backen_core::storage::crypto::new_kdf_params;
use backen_core::storage::public::{
    content_photo_id, ensure_signing_key, first_public_key, key_taken, list_recipes, public_key_path, publish_recipe,
    publishing_books, read_public_photo, recipe_path, rename_author, withdraw_recipe,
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
    assert_eq!(block_on(publishing_books(&store)).unwrap(), [A]);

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
    block_on(publish_recipe(&store, &crypto, A, &sign_key, &recipe, Some(PHOTO), None, "Omas Rezepte", PUBLISHED))
        .unwrap();

    let listing = block_on(list_recipes(&store, &crypto, &keys_of(&store, &crypto, &[A, B]))).unwrap();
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
    assert_eq!(
        block_on(read_public_photo(&store, shared.photo_id.as_deref().unwrap())).unwrap().as_deref(),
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
    detach_recipe(&mut book, &id);
    assert!(book.recipe(&id).unwrap().source.is_none());
}

#[test]
fn taken_over_recipes_follow_new_versions_but_keep_their_own_notes() {
    let (crypto, store) = (TestCrypto::new(), MemoryStore::new());
    let a = book_space(&crypto, A);
    let recipe = zopf();
    let key = block_on(ensure_signing_key(&store, &crypto, &a)).unwrap();
    let first = block_on(publish_recipe(&store, &crypto, A, &key, &recipe, None, None, "A", PUBLISHED)).unwrap();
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
        None,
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
    let listed = block_on(publish_recipe(&store, &crypto, A, &a_key, &recipe, None, None, "A", PUBLISHED)).unwrap();
    let path = recipe_path(A, &listed.public.recipe.recipe_id);

    overwrite(&store, &path, &read(&store, &path).text.replace("Zopfmehl", "Sand"));
    let listing = block_on(list_recipes(&store, &crypto, &keys_of(&store, &crypto, &[A, B]))).unwrap();
    assert_eq!((listing.recipes.len(), listing.rejected), (0, 1));

    // Signed by B, but placed as A's recipe.
    let as_a = Recipe {
        published: Some(Publication { recipe_id: listed.public.recipe.recipe_id.clone(), photo_id: None }),
        ..recipe
    };
    let forged = block_on(publish_recipe(&store, &crypto, B, &b_key, &as_a, None, None, "B", PUBLISHED)).unwrap();
    overwrite(&store, &path, &read(&store, &recipe_path(B, &forged.public.recipe.recipe_id)).text);
    let listing = block_on(list_recipes(&store, &crypto, &keys_of(&store, &crypto, &[A, B]))).unwrap();
    assert_eq!(listing.recipes.iter().map(|r| r.public.recipe.space_id.as_str()).collect::<Vec<_>>(), [B]);
    assert_eq!(listing.rejected, 1);
}

#[test]
fn recipes_can_be_renamed_and_withdrawn() {
    let (crypto, store) = (TestCrypto::new(), MemoryStore::new());
    let a = book_space(&crypto, A);
    let key = block_on(ensure_signing_key(&store, &crypto, &a)).unwrap();
    let listed = block_on(publish_recipe(&store, &crypto, A, &key, &zopf(), None, None, "Alt", PUBLISHED)).unwrap();
    let renamed = block_on(rename_author(&store, &crypto, &key, &listed, "Neu", "2026-12-20T10:00:00.000Z")).unwrap();
    let listing = block_on(list_recipes(&store, &crypto, &keys_of(&store, &crypto, &[A]))).unwrap();
    assert_eq!(listing.recipes[0].public.author, "Neu");
    block_on(withdraw_recipe(&store, &renamed)).unwrap();
    assert!(block_on(list_recipes(&store, &crypto, &keys_of(&store, &crypto, &[A]))).unwrap().recipes.is_empty());
}

#[test]
fn a_changed_recipe_is_noticed() {
    let (crypto, store) = (TestCrypto::new(), MemoryStore::new());
    let a = book_space(&crypto, A);
    let key = block_on(ensure_signing_key(&store, &crypto, &a)).unwrap();
    let recipe = zopf();
    let listed = block_on(publish_recipe(&store, &crypto, A, &key, &recipe, None, None, "A", PUBLISHED)).unwrap();
    let published = Recipe {
        published: Some(Publication { recipe_id: listed.public.recipe.recipe_id.clone(), photo_id: None }),
        ..recipe
    };
    assert!(!changed_since_published(&published, &listed.public.recipe));
    let changed = Recipe { favorite: true, last_baked: Some("2026-12-19".into()), ..published.clone() };
    assert!(!changed_since_published(&changed, &listed.public.recipe)); // own marks are not published
    let changed = Recipe { yields: "2 Zöpfe".into(), ..published };
    assert!(changed_since_published(&changed, &listed.public.recipe));
}
