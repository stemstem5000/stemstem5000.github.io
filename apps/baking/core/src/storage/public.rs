//! Recipes a book publishes for everyone else, as in Kochen.
//!
//! Every token can write every file in the data repository, so the files
//! themselves cannot stop someone else from changing a recipe. Instead each
//! book signs its recipes (ECDSA P-256). Its private key is stored encrypted
//! with the book's key; the public key lies openly next to the recipes. The
//! first public key ever stored for a book counts (the repository's history
//! shows which one that was), and each device remembers the keys it has seen.
//! A recipe changed by anyone else fails the check and is not shown.
//!
//! Published recipes and their photos are not encrypted: everyone with access
//! to the repository is meant to read them.

use std::collections::HashMap;

use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use spaces_core::Space;

use super::Error;
use super::crypto::{Crypto, PublicJwk, decrypt_text, encrypt_text};
use super::encoding::{base64_to_bytes, bytes_to_base64, hex};
use super::photos::is_photo_data_url;
use super::store::DataStore;
use crate::dates::{is_iso_datetime, iso_datetime_millis};
use crate::model::{Category, Recipe, SharedRecipe};
use crate::recipe_text::MAX_INGREDIENTS_LENGTH;
use crate::validation::{MAX_NAME_LENGTH, MAX_PAGE_PHOTOS, MAX_RECIPE_LENGTH, MAX_SHORT_LENGTH, is_hex_id, js_length};

/// A published recipe that is damaged or not signed by the book it claims.
fn invalid_recipe() -> Error {
    Error::InvalidContent(
        "Das veröffentlichte Rezept ist beschädigt oder nicht vom angegebenen Rezeptbuch signiert.".into(),
    )
}

/// Another key than the book's own counts for it.
pub fn key_taken() -> Error {
    Error::Other(
        "Für euer Rezeptbuch ist schon ein anderer Signaturschlüssel eingetragen. Deshalb könnt ihr nichts \
         veröffentlichen. Wende dich an den Admin."
            .into(),
    )
}

const KEY_FORMAT: &str = "baking-signing-key";
const SECRET_FORMAT: &str = "baking-signing-secret";
const RECIPE_FORMAT: &str = "baking-public-recipe";
const PHOTO_FORMAT: &str = "baking-public-photo";
/// 2 adds photos of ingredients and preparation. Recipes without them stay at 1,
/// which older app versions read.
fn format_version_of(recipe: &SharedRecipe) -> u64 {
    if recipe.has_page_photos() { 2 } else { 1 }
}
/// Longest book name, as in the spaces.
const MAX_AUTHOR: usize = 100;

/// Everything published: `keys`, `recipes` and `photos`.
const PUBLIC_DIR: &str = "public";
pub const RECIPES_DIR: &str = "public/recipes";
/// Public keys of the books that publish, one file per book.
pub const KEYS_DIR: &str = "public/keys";

pub fn public_key_path(space_id: &str) -> String {
    format!("{KEYS_DIR}/{space_id}.json")
}

pub fn signing_secret_path(space_id: &str) -> String {
    format!("households/{space_id}.signing.json")
}

pub fn recipe_path(space_id: &str, recipe_id: &str) -> String {
    format!("{RECIPES_DIR}/{space_id}/{recipe_id}.json")
}

pub fn public_photo_path(photo_id: &str) -> String {
    format!("public/photos/{photo_id}.json")
}

// Keys

/// The public key in one version of a book's key file; None if that version is not a valid key file for it.
pub fn parse_key_file(text: &str, space_id: &str) -> Option<PublicJwk> {
    let raw: Value = serde_json::from_str(text).ok()?;
    let fits = raw.get("format").and_then(Value::as_str) == Some(KEY_FORMAT)
        && raw.get("formatVersion").and_then(Value::as_f64) == Some(1.0)
        && raw.get("spaceId").and_then(Value::as_str) == Some(space_id)
        && is_hex_id(space_id);
    let key: PublicJwk = serde_json::from_value(raw.get("publicKey")?.clone()).ok()?;
    (fits && key.is_valid()).then_some(key)
}

fn serialize_key_file(space_id: &str, key: &PublicJwk) -> String {
    let file = json!({ "format": KEY_FORMAT, "formatVersion": 1, "spaceId": space_id, "publicKey": key });
    format!("{}\n", serde_json::to_string_pretty(&file).expect("values serialize"))
}

/// How many versions of a key file are looked at; a book writes it once.
const MAX_KEY_VERSIONS: usize = 300;

/// The book's public key: the first valid one ever stored for it. Later
/// versions of the file, written by anyone, do not count. None if there is none.
pub async fn first_public_key(store: &impl DataStore, space_id: &str) -> Result<Option<PublicJwk>, Error> {
    let path = public_key_path(space_id);
    let mut commits = Vec::new();
    let mut page = 1;
    while commits.len() < MAX_KEY_VERSIONS {
        let list = store.history(&path, page).await?;
        if list.is_empty() {
            break;
        }
        commits.extend(list.into_iter().map(|c| c.sha));
        page += 1;
    }
    commits.truncate(MAX_KEY_VERSIONS);
    for sha in commits.iter().rev() {
        if let Some(key) = store.read_at(&path, sha).await?.and_then(|text| parse_key_file(&text, space_id)) {
            return Ok(Some(key));
        }
    }
    Ok(None)
}

fn secret_context(space_id: &str) -> String {
    format!("{SECRET_FORMAT}:v1:{space_id}")
}

/// The book's private signing key; None if there is none, or only a file that is not the book's.
async fn read_secret<C: Crypto>(
    store: &impl DataStore,
    crypto: &C,
    space: &Space<C::Key>,
) -> Result<(Option<Value>, Option<String>), Error> {
    let Some(remote) = store.read(&signing_secret_path(&space.id)).await? else { return Ok((None, None)) };
    let raw: Option<Value> = serde_json::from_str(&remote.text).ok();
    let field = |k: &str| raw.as_ref().and_then(|r| r.get(k)).and_then(Value::as_str).map(str::to_owned);
    let iv = raw.as_ref().and_then(|r| r.get("cipher")).and_then(|c| c.get("iv")).and_then(Value::as_str);
    let fits = field("format").as_deref() == Some(SECRET_FORMAT) && field("spaceId").as_deref() == Some(&space.id);
    let (Some(iv), Some(data), true) = (iv, field("data"), fits) else { return Ok((None, Some(remote.sha))) };
    // Made by someone else if it does not open: replaced below.
    let jwk = decrypt_text(crypto, &space.key, iv, &data, &secret_context(&space.id))
        .await
        .ok()
        .and_then(|text| serde_json::from_str::<Value>(&text).ok());
    Ok((jwk, Some(remote.sha)))
}

async fn create_secret<C: Crypto>(
    store: &impl DataStore,
    crypto: &C,
    space: &Space<C::Key>,
    sha: Option<&str>,
) -> Result<Value, Error> {
    let (private_jwk, _) = crypto.generate_signing_key().await?;
    let encrypted = encrypt_text(crypto, &space.key, &private_jwk.to_string(), &secret_context(&space.id)).await?;
    let file = json!({
        "format": SECRET_FORMAT, "formatVersion": 1, "spaceId": space.id,
        "cipher": { "name": "AES-GCM", "iv": encrypted.iv }, "data": encrypted.data,
    });
    let text = format!("{}\n", serde_json::to_string_pretty(&file).expect("values serialize"));
    let message = format!("Signaturschlüssel für Rezeptbuch {}", space.id);
    store.write(&signing_secret_path(&space.id), &text, sha, &message).await?;
    Ok(private_jwk)
}

/// The book's signing key, created on first use: the private part encrypted
/// for the book, the public part openly as its key file. [`key_taken`] if
/// another public key was stored for the book first.
pub async fn ensure_signing_key<C: Crypto>(
    store: &impl DataStore,
    crypto: &C,
    space: &Space<C::Key>,
) -> Result<C::SignKey, Error> {
    let (mut secret, sha) = read_secret(store, crypto, space).await?;
    if secret.is_none() {
        secret = match create_secret(store, crypto, space, sha.as_deref()).await {
            Ok(jwk) => Some(jwk),
            // Another device of the book was quicker.
            Err(Error::Conflict) => Some(read_secret(store, crypto, space).await?.0.ok_or(Error::Conflict)?),
            Err(error) => return Err(error),
        };
    }
    let secret = secret.expect("set above");
    let own = PublicJwk::from_private(&secret).ok_or_else(key_taken)?;

    let mut first = first_public_key(store, &space.id).await?;
    if first.is_none() {
        let path = public_key_path(&space.id);
        let current = store.read(&path).await?;
        let message = format!("Öffentlicher Schlüssel für Rezeptbuch {}", space.id);
        match store
            .write(&path, &serialize_key_file(&space.id, &own), current.as_ref().map(|c| c.sha.as_str()), &message)
            .await
        {
            Ok(_) | Err(Error::Conflict) => {}
            Err(error) => return Err(error),
        }
        first = first_public_key(store, &space.id).await?;
    }
    if first.is_none_or(|key| key.key_id() != own.key_id()) {
        return Err(key_taken());
    }
    crypto.import_sign_key(&secret).await
}

// Recipes

/// A published recipe as it is listed.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct PublicRecipe {
    pub recipe: SharedRecipe,
    pub published_at: String,
    /// The publishing book's name.
    pub author: String,
}

/// Exactly the bytes that are signed. Book and recipe id are part of it,
/// so a recipe cannot be passed off as another one.
fn canonical(r: &SharedRecipe, published_at: &str, author: &str) -> Vec<u8> {
    let format_version = format_version_of(r);
    let mut value = json!([
        RECIPE_FORMAT,
        format_version,
        r.space_id,
        r.recipe_id,
        r.version,
        published_at,
        r.name,
        r.category,
        r.tags,
        r.yields,
        r.oven,
        r.ingredients,
        r.recipe,
        r.photo_id,
        author
    ]);
    if format_version == 2
        && let Some(list) = value.as_array_mut()
    {
        list.extend([json!(r.ingredient_photos), json!(r.recipe_photos)]);
    }
    value.to_string().into_bytes()
}

pub async fn sign_recipe<C: Crypto>(crypto: &C, key: &C::SignKey, recipe: &PublicRecipe) -> Result<String, Error> {
    let r = &recipe.recipe;
    let signature = crypto.sign(key, &canonical(r, &recipe.published_at, &recipe.author)).await?;
    let mut file = json!({
        "format": RECIPE_FORMAT, "formatVersion": format_version_of(r), "spaceId": r.space_id,
        "recipeId": r.recipe_id, "version": r.version, "publishedAt": recipe.published_at, "name": r.name,
        "category": r.category, "tags": r.tags, "yields": r.yields, "oven": r.oven,
        "ingredients": r.ingredients, "recipe": r.recipe, "photoId": r.photo_id,
        "author": recipe.author, "signature": bytes_to_base64(&signature),
    });
    if r.has_page_photos() {
        file["ingredientPhotos"] = json!(r.ingredient_photos);
        file["recipePhotos"] = json!(r.recipe_photos);
    }
    Ok(format!("{}\n", serde_json::to_string_pretty(&file).expect("values serialize")))
}

/// The fields of a recipe file, checked.
fn parse_recipe_file(text: &str) -> Option<(PublicRecipe, Vec<u8>)> {
    let raw: Value = serde_json::from_str(text).ok()?;
    let string = |k: &str| raw.get(k).and_then(Value::as_str);
    let limited = |k: &str, max: usize| string(k).filter(|t| js_length(t) <= max).map(str::to_owned);
    let version = raw.get("version").and_then(Value::as_u64).filter(|v| (1..=9_007_199_254_740_991).contains(v))?;
    let published_at = string("publishedAt").filter(|t| is_iso_datetime(t))?;
    let name = string("name").filter(|n| !n.trim().is_empty() && js_length(n.trim()) <= MAX_NAME_LENGTH)?;
    let category: Category = serde_json::from_value(raw.get("category")?.clone()).ok()?;
    let tags: Vec<String> = serde_json::from_value(raw.get("tags")?.clone()).ok()?;
    let photo_id = match raw.get("photoId")? {
        Value::Null => None,
        v => Some(v.as_str().filter(|id| is_hex_id(id))?.to_owned()),
    };
    let photo_list = |k: &str| -> Option<Vec<String>> {
        let ids: Vec<String> = serde_json::from_value(raw.get(k)?.clone()).ok()?;
        (ids.len() <= MAX_PAGE_PHOTOS && ids.iter().all(|id| is_hex_id(id))).then_some(ids)
    };
    let author = string("author").filter(|a| js_length(a.trim()) <= MAX_AUTHOR)?.trim().to_owned();
    let (ingredient_photos, recipe_photos) = match raw.get("formatVersion").and_then(Value::as_u64)? {
        1 => (vec![], vec![]),
        2 => (photo_list("ingredientPhotos")?, photo_list("recipePhotos")?),
        _ => return None,
    };
    let signature = base64_to_bytes(string("signature").filter(|s| !s.is_empty())?)?;
    let valid = string("format") == Some(RECIPE_FORMAT)
        && string("spaceId").is_some_and(is_hex_id)
        && string("recipeId").is_some_and(is_hex_id)
        && tags.len() <= 20
        && tags.iter().all(|t| !t.trim().is_empty() && js_length(t.trim()) <= 30);
    if !valid {
        return None;
    }
    let recipe = SharedRecipe {
        space_id: string("spaceId")?.to_owned(),
        recipe_id: string("recipeId")?.to_owned(),
        version,
        name: name.trim().to_owned(),
        category,
        tags: tags.iter().map(|t| t.trim().to_owned()).collect(),
        yields: limited("yields", MAX_SHORT_LENGTH)?,
        oven: limited("oven", MAX_SHORT_LENGTH)?,
        ingredients: limited("ingredients", MAX_INGREDIENTS_LENGTH)?,
        recipe: limited("recipe", MAX_RECIPE_LENGTH)?,
        photo_id,
        ingredient_photos,
        recipe_photos,
    };
    Some((PublicRecipe { recipe, published_at: published_at.to_owned(), author }, signature))
}

/// Checks format, place and signature; `Error::InvalidContent` if anything is off.
pub async fn verify_recipe<C: Crypto>(
    crypto: &C,
    text: &str,
    space_id: &str,
    recipe_id: &str,
    key: &C::VerifyKey,
) -> Result<PublicRecipe, Error> {
    let (public, signature) = parse_recipe_file(text).ok_or_else(invalid_recipe)?;
    if public.recipe.space_id != space_id || public.recipe.recipe_id != recipe_id {
        return Err(invalid_recipe());
    }
    let signed = canonical(&public.recipe, &public.published_at, &public.author);
    if !crypto.verify(key, &signature, &signed).await {
        return Err(invalid_recipe());
    }
    Ok(public)
}

/// One published recipe as it is now, checked with the book's first public
/// key; None if it was withdrawn or the book has no key.
pub async fn read_recipe<C: Crypto>(
    store: &impl DataStore,
    crypto: &C,
    space_id: &str,
    recipe_id: &str,
) -> Result<Option<PublicRecipe>, Error> {
    let Some(file) = store.read(&recipe_path(space_id, recipe_id)).await? else { return Ok(None) };
    let Some(key) = first_public_key(store, space_id).await? else { return Ok(None) };
    let key = crypto.import_verify_key(&key).await?;
    verify_recipe(crypto, &file.text, space_id, recipe_id, &key).await.map(Some)
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ListedRecipe {
    pub public: PublicRecipe,
    /// Needed to publish the next version or to withdraw it.
    pub sha: String,
}

#[derive(Clone, Debug, PartialEq, Default)]
pub struct RecipeListing {
    pub recipes: Vec<ListedRecipe>,
    /// Files that are not genuine recipes of a known book: changed by someone else, or broken.
    pub rejected: usize,
}

/// The id in a file name such as `0123456789abcdef.json`.
fn id_of_file(file_name: &str) -> Option<&str> {
    file_name.strip_suffix(".json").filter(|id| is_hex_id(id))
}

/// What is published, without the content: from one request.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct PublicFiles {
    /// The books that have a public key, so their recipes can be checked.
    pub publishers: Vec<String>,
    recipes: Vec<RecipeFile>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct RecipeFile {
    space_id: String,
    recipe_id: String,
    sha: String,
}

pub async fn public_files(store: &impl DataStore) -> Result<PublicFiles, Error> {
    let mut files = PublicFiles::default();
    for file in store.tree(PUBLIC_DIR).await? {
        match file.path.split('/').collect::<Vec<_>>()[..] {
            ["keys", name] => files.publishers.extend(id_of_file(name).map(str::to_owned)),
            ["recipes", space_id, name] => files.recipes.extend(id_of_file(name).map(|recipe_id| RecipeFile {
                space_id: space_id.to_owned(),
                recipe_id: recipe_id.to_owned(),
                sha: file.sha.clone(),
            })),
            _ => {}
        }
    }
    Ok(files)
}

/// All published recipes of the books whose keys are given. Only what is not
/// among the `known` ones in the same version is read (and checked) again.
pub async fn list_recipes<C: Crypto>(
    store: &impl DataStore,
    crypto: &C,
    files: &PublicFiles,
    keys: &HashMap<String, C::VerifyKey>,
    known: &[ListedRecipe],
) -> Result<RecipeListing, Error> {
    let found = futures_util::future::join_all(files.recipes.iter().map(|file| async move {
        let RecipeFile { space_id, recipe_id, sha } = file;
        let Some(key) = keys.get(space_id) else { return Ok(None) };
        let same = |k: &&ListedRecipe| {
            let recipe = &k.public.recipe;
            k.sha == *sha && recipe.space_id == *space_id && recipe.recipe_id == *recipe_id
        };
        if let Some(listed) = known.iter().find(same) {
            return Ok(Some(Ok(listed.clone())));
        }
        let Some(remote) = store.read(&recipe_path(space_id, recipe_id)).await? else { return Ok(None) };
        match verify_recipe(crypto, &remote.text, space_id, recipe_id, key).await {
            Ok(public) => Ok(Some(Ok(ListedRecipe { public, sha: remote.sha }))),
            Err(Error::InvalidContent(_)) => Ok(Some(Err(()))),
            Err(error) => Err(error),
        }
    }))
    .await;
    let mut listing = RecipeListing::default();
    for result in found {
        match result? {
            Some(Ok(recipe)) => listing.recipes.push(recipe),
            Some(Err(())) => listing.rejected += 1,
            None => {}
        }
    }
    Ok(listing)
}

/// The photos to publish with a recipe, as data URLs.
#[derive(Clone, Debug, Default)]
pub struct RecipePhotos {
    /// Of the result.
    pub main: Option<String>,
    pub ingredients: Vec<String>,
    pub recipe: Vec<String>,
}

async fn write_public_photos(store: &impl DataStore, photos: &[String]) -> Result<Vec<String>, Error> {
    let mut ids = Vec::new();
    for photo in photos {
        ids.push(write_public_photo(store, photo).await?);
    }
    Ok(ids)
}

/// Publishes the recipe for the others, or a new version of it.
/// Returns what was published.
#[allow(clippy::too_many_arguments)]
pub async fn publish_recipe<C: Crypto>(
    store: &impl DataStore,
    crypto: &C,
    space_id: &str,
    key: &C::SignKey,
    recipe: &Recipe,
    photos: &RecipePhotos,
    previous: Option<&ListedRecipe>,
    author: &str,
    now: &str,
) -> Result<ListedRecipe, Error> {
    let photo_id = match &photos.main {
        Some(photo) => Some(write_public_photo(store, photo).await?),
        None => None,
    };
    let ingredient_photos = write_public_photos(store, &photos.ingredients).await?;
    let recipe_photos = write_public_photos(store, &photos.recipe).await?;
    let now_ms = iso_datetime_millis(now).unwrap_or(0).max(0) as u64;
    let shared = SharedRecipe {
        space_id: space_id.to_owned(),
        recipe_id: previous
            .map(|p| p.public.recipe.recipe_id.clone())
            .or_else(|| recipe.published.as_ref().map(|p| p.recipe_id.clone()))
            .unwrap_or_else(|| crypto.random_hex(8)),
        // Based on the time, so it keeps growing even if the file was deleted in between.
        version: now_ms.max(previous.map_or(0, |p| p.public.recipe.version) + 1),
        name: recipe.name.trim().to_owned(),
        category: recipe.category,
        tags: recipe.tags.clone(),
        yields: recipe.yields.clone(),
        oven: recipe.oven.clone(),
        ingredients: recipe.ingredients.clone(),
        recipe: recipe.recipe.clone(),
        photo_id,
        ingredient_photos,
        recipe_photos,
    };
    let public = PublicRecipe { recipe: shared, published_at: now.to_owned(), author: author.trim().to_owned() };
    let path = recipe_path(space_id, &public.recipe.recipe_id);
    let sha = match previous {
        Some(p) => Some(p.sha.clone()),
        None => store.read(&path).await?.map(|f| f.sha),
    };
    let text = sign_recipe(crypto, key, &public).await?;
    let message = format!("Rezept «{}» veröffentlicht", public.recipe.name);
    let sha = store.write(&path, &text, sha.as_deref(), &message).await?;
    Ok(ListedRecipe { public, sha })
}

/// Publishes the same recipe again under the book's new name (after a rename).
pub async fn rename_author<C: Crypto>(
    store: &impl DataStore,
    crypto: &C,
    key: &C::SignKey,
    listed: &ListedRecipe,
    author: &str,
    now: &str,
) -> Result<ListedRecipe, Error> {
    let now_ms = iso_datetime_millis(now).unwrap_or(0).max(0) as u64;
    let mut public = listed.public.clone();
    public.recipe.version = now_ms.max(public.recipe.version + 1);
    public.published_at = now.to_owned();
    public.author = author.trim().to_owned();
    let path = recipe_path(&public.recipe.space_id, &public.recipe.recipe_id);
    let text = sign_recipe(crypto, key, &public).await?;
    let message = format!("Rezept «{}»: Name des Rezeptbuchs", public.recipe.name);
    let sha = store.write(&path, &text, Some(&listed.sha), &message).await?;
    Ok(ListedRecipe { public, sha })
}

pub async fn withdraw_recipe(store: &impl DataStore, listed: &ListedRecipe) -> Result<(), Error> {
    let r = &listed.public.recipe;
    let message = format!("Rezept «{}» zurückgezogen", r.name);
    store.remove(&recipe_path(&r.space_id, &r.recipe_id), &listed.sha, &message).await
}

// Photos of published recipes: the id is derived from the content, so a changed file is noticed.

pub fn content_photo_id(data_url: &str) -> String {
    hex(&Sha256::digest(data_url.as_bytes())[..8])
}

fn parse_public_photo(text: &str, photo_id: &str) -> Option<String> {
    let raw: Value = serde_json::from_str(text).ok()?;
    let data_url = raw.get("dataUrl")?.as_str()?;
    let fits = raw.get("format").and_then(Value::as_str) == Some(PHOTO_FORMAT)
        && raw.get("formatVersion").and_then(Value::as_f64) == Some(1.0)
        && raw.get("photoId").and_then(Value::as_str) == Some(photo_id)
        && is_hex_id(photo_id)
        && is_photo_data_url(data_url)
        && content_photo_id(data_url) == photo_id;
    fits.then(|| data_url.to_owned())
}

pub async fn write_public_photo(store: &impl DataStore, data_url: &str) -> Result<String, Error> {
    if !is_photo_data_url(data_url) {
        return Err(Error::InvalidContent("Das Foto ist beschädigt oder kein Bild.".into()));
    }
    let photo_id = content_photo_id(data_url);
    let path = public_photo_path(&photo_id);
    let current = store.read(&path).await?;
    if current.as_ref().is_some_and(|c| parse_public_photo(&c.text, &photo_id).is_some()) {
        return Ok(photo_id);
    }
    let text = format!(
        "{}\n",
        json!({ "format": PHOTO_FORMAT, "formatVersion": 1, "photoId": photo_id, "dataUrl": data_url })
    );
    let message = format!("Foto {photo_id} veröffentlicht");
    match store.write(&path, &text, current.as_ref().map(|c| c.sha.as_str()), &message).await {
        // Someone published the same photo at the same time.
        Ok(_) | Err(Error::Conflict) => Ok(photo_id),
        Err(error) => Err(error),
    }
}

/// The public photo; None if there is none. `Error::InvalidContent` if the file does not match its id.
pub async fn read_public_photo(store: &impl DataStore, photo_id: &str) -> Result<Option<String>, Error> {
    if !is_hex_id(photo_id) {
        return Ok(None);
    }
    let Some(remote) = store.read(&public_photo_path(photo_id)).await? else { return Ok(None) };
    parse_public_photo(&remote.text, photo_id)
        .map(Some)
        .ok_or_else(|| Error::InvalidContent("Das Foto ist beschädigt oder kein Bild.".into()))
}
