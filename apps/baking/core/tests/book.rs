//! The recipe book: validation, merging, the local file and photos.

use backen_core::emoji::recipe_emoji;
use backen_core::format::format_ago;
use backen_core::storage::crypto::new_kdf_params;
use backen_core::storage::document::{
    MAX_REVISIONS, OpenedBook, append_revision, create_document, export_book, latest_revision, parse_document,
    read_book_file, referenced_photo_ids, restore_revision, serialize_document,
};
use backen_core::storage::photos::{PHOTOS, photo_path};
use backen_core::storage::{Crypto, DataStore};
use backen_core::{
    Category, RecipeBook, SPACE_APP, add_recipe, create_example_book, merge_books, parse_tags, update_recipe,
    validate_book, validate_book_value,
};
use serde_json::{Value, json};
use spaces_core::MemoryStore;
use spaces_core::testing::{TestCrypto, block_on};

const NOW: &str = "2026-12-19T10:00:00.000Z";
const PHOTO: &str = "data:image/jpeg;base64,/9j/4AAQSkZJRg==";
const PHOTO_ID: &str = "aaaaaaaaaaaaaaaa";
const SPACE_ID: &str = "0123456789abcdef";

fn book_with(names: &[&str]) -> RecipeBook {
    let mut book = RecipeBook::default();
    for (i, name) in names.iter().enumerate() {
        add_recipe(&mut book, name, Category::Cake);
        book.recipes[i].id = format!("recipe-{}", i + 1);
    }
    book
}

#[test]
fn the_app_keeps_its_spaces_in_its_own_folder() {
    assert_eq!(SPACE_APP.data_dir, "baking");
    assert_eq!(SPACE_APP.storage_prefix, "backen-app");
}

#[test]
fn the_examples_are_valid() {
    let book = create_example_book();
    assert!(book.recipes.len() >= 3);
    assert_eq!(validate_book(&book).unwrap(), book);
}

#[test]
fn new_recipes_never_get_the_id_of_a_deleted_one() {
    let mut book = book_with(&["Zopf", "Brownies"]);
    let deleted = book.recipes.remove(0).id;
    let added = add_recipe(&mut book, "Wähe", Category::Savory);
    assert!(added != deleted && added != book.recipes[0].id);
    assert!(validate_book(&book).is_ok());
}

#[test]
fn validation_trims_and_reports_paths() {
    let mut book = book_with(&["  Zopf  ", "Brownies"]);
    let normalized = validate_book(&book).unwrap();
    assert_eq!(normalized.recipes[0].name, "Zopf");

    update_recipe(&mut book, "recipe-2", |r| {
        r.name = " ".into();
        r.last_baked = Some("2026-02-30".into());
        r.photo_id = Some("not hex".into());
    });
    let paths: Vec<String> = validate_book(&book).unwrap_err().into_iter().map(|i| i.path).collect();
    assert_eq!(paths, ["recipes.1.name", "recipes.1.photoId", "recipes.1.lastBaked"]);
}

#[test]
fn duplicate_ids_are_refused() {
    let mut book = book_with(&["Zopf", "Brownies"]);
    book.recipes[1].id = "recipe-1".into();
    assert!(validate_book(&book).is_err());
}

#[test]
fn optional_fields_may_be_missing_and_unknown_categories_are_refused() {
    let book =
        validate_book_value(json!({ "recipes": [{ "id": "recipe-1", "name": "Zopf", "category": "bread" }] })).unwrap();
    assert!(book.recipes[0].tags.is_empty() && !book.recipes[0].favorite);
    let error = validate_book_value(json!({ "recipes": [{ "id": "recipe-1", "name": "Zopf", "category": "pasta" }] }))
        .unwrap_err();
    assert_eq!(error[0].path, "recipes.0.category");
}

#[test]
fn tags_are_split_cleaned_and_unique() {
    assert_eq!(parse_tags(" Weihnachten, glutenfrei,,Weihnachten "), ["Weihnachten", "glutenfrei"]);
}

#[test]
fn merging_keeps_both_sides_field_by_field() {
    let base = book_with(&["Zopf", "Brownies"]);
    let mut mine = base.clone();
    update_recipe(&mut mine, "recipe-1", |r| r.ingredients = "500 g Mehl".into());
    let mut theirs = base.clone();
    update_recipe(&mut theirs, "recipe-1", |r| r.favorite = true);
    theirs.recipes.remove(1);

    let merged = merge_books(&base, &mine, &theirs);
    assert_eq!(merged.recipes.len(), 1);
    assert_eq!(merged.recipes[0].ingredients, "500 g Mehl");
    assert!(merged.recipes[0].favorite);
}

#[test]
fn recipes_added_on_two_devices_at_once_are_both_kept() {
    let base = book_with(&["Zopf"]);
    let mut mine = base.clone();
    add_recipe(&mut mine, "Brownies", Category::Cake);
    let mut theirs = base.clone();
    add_recipe(&mut theirs, "Mailänderli", Category::Cookies);
    assert_both_are_kept(&base, &mine, &theirs);

    // Versions before December 2026 counted: both picked the same id.
    mine.recipes[1].id = "recipe-2".into();
    theirs.recipes[1].id = "recipe-2".into();
    assert_both_are_kept(&base, &mine, &theirs);
}

fn assert_both_are_kept(base: &RecipeBook, mine: &RecipeBook, theirs: &RecipeBook) {
    let merged = merge_books(base, mine, theirs);
    let names: Vec<&str> = merged.recipes.iter().map(|r| r.name.as_str()).collect();
    assert_eq!(names, ["Zopf", "Mailänderli", "Brownies"]);
    assert!(validate_book(&merged).is_ok());
}

#[test]
fn the_local_file_keeps_versions_and_restores_old_ones() {
    let doc = create_document("Backbuch", book_with(&["Zopf"]), "Neu", NOW);
    let doc = append_revision(&doc, &book_with(&["Zopf", "Brownies"]), " zwei ", NOW).unwrap();
    assert_eq!(latest_revision(&doc).note, "zwei");
    let doc = restore_revision(&doc, 1, NOW).unwrap();
    assert_eq!(latest_revision(&doc).version, 3);
    assert_eq!(latest_revision(&doc).book.recipes.len(), 1);
    assert_eq!(parse_document(&serialize_document(&doc, None)).unwrap(), doc);

    let mut many = doc;
    for _ in 0..MAX_REVISIONS + 5 {
        many = append_revision(&many, &book_with(&["Zopf"]), "", NOW).unwrap();
    }
    assert_eq!(many.revisions.len(), MAX_REVISIONS);
}

#[test]
fn files_of_other_apps_are_refused() {
    assert!(parse_document(r#"{"format":"meal-plan-app","formatVersion":1}"#).is_err());
    assert!(parse_document("kein json").is_err());
}

#[test]
fn photos_go_into_the_file_and_a_copy_becomes_a_new_book() {
    let mut book = book_with(&["Zopf"]);
    book.recipes[0].photo_id = Some(PHOTO_ID.into());
    let doc = create_document("Backbuch", book.clone(), "Neu", NOW);
    assert_eq!(referenced_photo_ids(&doc), [PHOTO_ID]);
    let photos: serde_json::Map<String, Value> = [(PHOTO_ID.to_owned(), Value::from(PHOTO))].into_iter().collect();
    let read = parse_document(&serialize_document(&doc, Some(&photos))).unwrap();
    assert_eq!(read.photos.as_ref(), Some(&photos));

    let copy = export_book("Omas Rezepte", &book, &photos, NOW);
    let Ok(OpenedBook::Copy(opened)) = read_book_file(&copy, "egal.json", NOW) else { panic!("a copy") };
    assert_eq!(opened.name, "Omas Rezepte");
    assert_eq!(latest_revision(&opened).book, book);
    assert_eq!(opened.photos, Some(photos));
}

#[test]
fn online_photos_are_stored_encrypted() {
    let (crypto, store) = (TestCrypto::new(), MemoryStore::new());
    let key = block_on(crypto.derive_key("eine lange passphrase", &new_kdf_params(&crypto, 1000))).unwrap();
    let id = block_on(PHOTOS.write(&store, &crypto, &key, SPACE_ID, PHOTO)).unwrap();
    let file = block_on(store.read(&photo_path(SPACE_ID, &id))).unwrap().unwrap();
    assert!(!file.text.contains("/9j/"));
    let start =
        format!(r#"{{"format":"baking-photo","formatVersion":1,"spaceId":"{SPACE_ID}","photoId":"{id}","cipher""#);
    assert!(file.text.starts_with(&start) && file.text.ends_with("}\n"), "{}", file.text);
    assert_eq!(block_on(PHOTOS.read(&store, &crypto, &key, SPACE_ID, &id)).unwrap().as_deref(), Some(PHOTO));
}

#[test]
fn symbols_and_durations() {
    assert_eq!(recipe_emoji("Linzertorte", None), Some("🎂"));
    assert_eq!(recipe_emoji("Apfelkuchen", None), Some("🍎"));
    assert_eq!(recipe_emoji("Schoggikuchen", None), Some("🍫"));
    let book = create_example_book();
    assert_eq!(recipe_emoji("Etwas", Some(&book.recipes[0])), Some("🍞"));
    assert_eq!(format_ago(1), "gestern");
    assert_eq!(format_ago(400), "vor 13 Monaten");
    assert_eq!(format_ago(800), "vor 2 Jahren");
}

#[test]
fn a_new_recipe_never_mixes_with_one_deleted_just_before() {
    let base = book_with(&["Zopf", "Brownies"]);
    let mut mine = base.clone();
    let deleted = mine.recipes.pop().unwrap().id;
    let added = add_recipe(&mut mine, "Linzertorte", Category::Torte);
    // Meanwhile someone still works on the deleted one.
    let mut theirs = base.clone();
    update_recipe(&mut theirs, &deleted, |r| r.ingredients = "200 g Schokolade".into());

    let merged = merge_books(&base, &mine, &theirs);
    let recipe = merged.recipe(&added).unwrap();
    assert_eq!((recipe.name.as_str(), recipe.ingredients.as_str()), ("Linzertorte", ""));
}
