//! Files made by the TypeScript app (see fixtures/generate.test.ts.txt) must be read
//! by the Rust app, and what Rust writes must be byte for byte the same.

mod common;

use common::{MONDAY, TestCrypto, block_on, large_plan, test_plan};
use mahlzeiten_core::storage::REGISTRY_FORMAT;
use mahlzeiten_core::storage::crypto::{PublicJwk, decrypt_text};
use mahlzeiten_core::storage::household::SpaceFile;
use mahlzeiten_core::storage::household::{SpaceContent, decrypt_space, encrypt_space, serialize_space_file};
use mahlzeiten_core::storage::photos::decrypt_photo;
use mahlzeiten_core::storage::plan_document::{export_plan, parse_document, serialize_document};
use mahlzeiten_core::storage::public_recipes::{
    content_photo_id, parse_key_file, public_photo_path, read_public_photo, verify_recipe,
};
use mahlzeiten_core::storage::registry::{sign_registry, verify_registry};
use mahlzeiten_core::storage::{Crypto, DataStore, Error, MemoryStore};
use mahlzeiten_core::{MealPlan, create_example_plan, suggest_plan};
use serde_json::Value;

const ID: &str = "0123456789abcdef";

fn parse_household_file(text: &str, id: &str) -> Result<SpaceFile, Error> {
    mahlzeiten_core::storage::household::parse_space_file::<MealPlan>(text, id)
}
const PHOTO: &str = "data:image/jpeg;base64,/9j/4AAQSkZJRg==";

fn fixture(name: &str) -> String {
    std::fs::read_to_string(format!("{}/tests/fixtures/{name}", env!("CARGO_MANIFEST_DIR"))).unwrap()
}

fn pretty(plan: &MealPlan) -> String {
    serde_json::to_string_pretty(plan).unwrap()
}

/// The plan the fixtures were made from.
fn fixture_plan() -> MealPlan {
    let mut plan = test_plan();
    plan.meals[0].photo_id = Some("aaaaaaaaaaaaaaaa".into());
    plan.meals[0].note = "Für Gäste «gut» – 😀".into();
    plan
}

#[test]
fn suggestions_are_the_same_as_in_the_typescript_app() {
    assert_eq!(pretty(&suggest_plan(&test_plan(), MONDAY, 7)), fixture("suggest-test-7.json"));
    assert_eq!(pretty(&suggest_plan(&large_plan(), MONDAY, 1)), fixture("suggest-large-1.json"));
    assert_eq!(pretty(&suggest_plan(&create_example_plan(), MONDAY, 3)), fixture("suggest-example-3.json"));
    assert_eq!(pretty(&create_example_plan()), fixture("example-plan.json"));
}

#[test]
fn plan_documents_are_read_and_written_byte_for_byte() {
    let text = fixture("document.json");
    let doc = parse_document(&text).unwrap();
    assert_eq!(doc.name, "Wochenplan Müller");
    assert_eq!(doc.revisions[0].plan, fixture_plan());
    assert_eq!(serialize_document(&doc, doc.photos.as_ref()), text);
}

#[test]
fn exported_copies_are_written_byte_for_byte() {
    let photos = [("aaaaaaaaaaaaaaaa".to_owned(), Value::from(PHOTO))].into_iter().collect();
    let text = export_plan("Wochenplan Müller", &fixture_plan(), &photos, "2026-11-28T12:00:00.000Z");
    assert_eq!(text, fixture("export.json"));
}

#[test]
fn household_files_open_and_are_written_the_same_way() {
    let crypto = TestCrypto::new();
    let text = fixture("household.json");
    let file = parse_household_file(&text, ID).unwrap();
    assert_eq!(serialize_space_file(&file), text);
    let key = block_on(crypto.derive_key("geheim", &file.kdf)).unwrap();
    let content: SpaceContent<MealPlan> = block_on(decrypt_space(&crypto, &key, &file)).unwrap();
    assert_eq!(
        (content.document.clone(), content.revision, content.saved_at.as_str()),
        (fixture_plan(), 1, "2026-12-13T10:00:00.000Z")
    );

    // The encrypted text is the same as the one TypeScript writes.
    let context = format!("meal-plan-household:v1:{ID}");
    let plain = block_on(decrypt_text(&crypto, &key, &file.cipher.iv, &file.data, &context)).unwrap();
    let ours = block_on(encrypt_space(&crypto, &key, &file.kdf, ID, &content)).unwrap();
    let our_plain = block_on(decrypt_text(&crypto, &key, &ours.cipher.iv, &ours.data, &context)).unwrap();
    assert_eq!(our_plain, plain);
}

#[test]
fn shared_photos_open() {
    let crypto = TestCrypto::new();
    let file = parse_household_file(&fixture("household.json"), ID).unwrap();
    let key = block_on(crypto.derive_key("geheim", &file.kdf)).unwrap();
    let photo = block_on(decrypt_photo(&crypto, &key, ID, "aaaaaaaaaaaaaaaa", &fixture("photo.json"))).unwrap();
    assert_eq!(photo, PHOTO);
}

#[test]
fn signed_registries_are_accepted_and_signed_the_same_way() {
    let crypto = TestCrypto::new();
    let public: PublicJwk = serde_json::from_str(&fixture("admin-public.json")).unwrap();
    let key = block_on(crypto.import_verify_key(&public)).unwrap();
    let text = fixture("registry.json");
    let households = block_on(verify_registry(&crypto, &key, REGISTRY_FORMAT, &text)).unwrap();
    assert_eq!(households[0].label, "Familie Müller");

    // Signatures are random, so compare everything but the signature.
    let (private, _) = block_on(crypto.generate_signing_key()).unwrap();
    let ours = block_on(sign_registry(
        &crypto,
        &block_on(crypto.import_sign_key(&private)).unwrap(),
        REGISTRY_FORMAT,
        &households,
    ))
    .unwrap();
    let without_signature = |t: &str| t.lines().filter(|l| !l.contains("\"signature\"")).collect::<Vec<_>>().join("\n");
    assert_eq!(without_signature(&ours), without_signature(&text));
}

#[test]
fn published_recipes_and_their_photos_are_accepted() {
    let crypto = TestCrypto::new();
    let public = parse_key_file(&fixture("key-file.json"), ID).unwrap();
    let key = block_on(crypto.import_verify_key(&public)).unwrap();
    let recipe_id = fixture("recipe-id.txt");
    let recipe = block_on(verify_recipe(&crypto, &fixture("recipe.json"), ID, &recipe_id, &key)).unwrap();
    assert_eq!(
        (recipe.recipe.ingredients.as_str(), recipe.recipe.recipe.as_str()),
        ("2 Zwiebeln\n- Reis", "Anbraten …")
    );

    let photo_id = fixture("public-photo-id.txt");
    assert_eq!(content_photo_id(PHOTO), photo_id);
    let store = MemoryStore::new();
    block_on(store.write(&public_photo_path(&photo_id), &fixture("public-photo.json"), None, "")).unwrap();
    assert_eq!(block_on(read_public_photo(&store, &photo_id)).unwrap().as_deref(), Some(PHOTO));
}

#[test]
fn the_signing_secret_opens_and_its_key_signs() {
    let crypto = TestCrypto::new();
    let file = parse_household_file(&fixture("household.json"), ID).unwrap();
    let key = block_on(crypto.derive_key("geheim", &file.kdf)).unwrap();
    let secret_file: Value = serde_json::from_str(&fixture("secret-file.json")).unwrap();
    let (iv, data) = (secret_file["cipher"]["iv"].as_str().unwrap(), secret_file["data"].as_str().unwrap());
    let secret = block_on(decrypt_text(&crypto, &key, iv, data, &format!("meal-plan-signing-secret:v1:{ID}"))).unwrap();
    let jwk: Value = serde_json::from_str(&secret).unwrap();
    let sign_key = block_on(crypto.import_sign_key(&jwk)).unwrap();
    let public = parse_key_file(&fixture("key-file.json"), ID).unwrap();
    assert_eq!(PublicJwk::from_private(&jwk), Some(public.clone()));
    let verify_key = block_on(crypto.import_verify_key(&public)).unwrap();
    let signature = block_on(crypto.sign(&sign_key, b"probe")).unwrap();
    assert!(block_on(crypto.verify(&verify_key, &signature, b"probe")));
}
