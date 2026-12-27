//! Spaces in the data repository, with a small test document. Ported from the
//! storage tests of the meal planner, where this code came from.

use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use spaces_core::crypto::{encrypt_text, new_kdf_params, new_random_key, random_key_params};
use spaces_core::device::{KnownSpace, SpaceList};
use spaces_core::encoding::{from_base64_url, to_base64_url};
use spaces_core::links::{
    AccessGrant, Commit, DeviceAccess, SESSION_GAP_MS, SpaceRequest, access_link, days_until, group_commits,
    is_old_invite, message_author, parse_access, parse_request, request_link, sign_message,
};
use spaces_core::plain_name::{has_plain_name, only_removed_name, remove_plain_name};
use spaces_core::space::{
    Cipher, EditStamp, MAX_NAME, Member, SpaceContent, SpaceFile, change_people, changed_elsewhere, copy_name,
    create_space, create_space_with, delete_space, deleted_on_purpose, encrypt_space, find_by_passphrase,
    find_restorable, is_alone, leave_space, load_space, load_version, rekey_space, restore_space, save_space,
    save_space_with, serialize_space_file, space_path, with_member,
};
use spaces_core::testing::{TestCrypto, block_on};
use spaces_core::{
    Crypto, DataStore, DirEntry, Error, KdfParams, MemoryStore, RemoteFile, Space, SpaceDocument, Synced,
    ValidationIssue,
};

const NOW: &str = "2026-12-13T10:00:00.000Z";
const ID: &str = "0123456789abcdef";
const OTHER: &str = "fedcba9876543210";
/// After [`NOW`].
const LATER: &str = "2026-12-13T11:00:00.000Z";
const EVENING: &str = "2026-12-13T20:00:00.000Z";
type Key = [u8; 32];

/// An edit made on this device (one editor) at that time.
fn stamp(at: &str) -> EditStamp {
    EditStamp { editor: "00000000000000aa".into(), at: at.into() }
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
struct Note {
    id: String,
    text: String,
}

/// A list of notes; changes are merged per note.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
struct Notes {
    notes: Vec<Note>,
}

impl Notes {
    fn of(texts: &[&str]) -> Self {
        Notes { notes: texts.iter().enumerate().map(|(i, t)| note(&format!("n{i}"), t)).collect() }
    }

    fn with(mut self, id: &str, text: &str) -> Self {
        match self.notes.iter_mut().find(|n| n.id == id) {
            Some(n) => n.text = text.into(),
            None => self.notes.push(note(id, text)),
        }
        self
    }

    fn text(&self, id: &str) -> Option<&str> {
        self.notes.iter().find(|n| n.id == id).map(|n| n.text.as_str())
    }
}

fn note(id: &str, text: &str) -> Note {
    Note { id: id.into(), text: text.into() }
}

impl SpaceDocument for Notes {
    const FILE_FORMAT: &'static str = "notes-space";
    const CONTENT_KEY: &'static str = "notes";

    fn validate(value: Value) -> Result<Self, Vec<ValidationIssue>> {
        serde_json::from_value(value).map_err(|e| vec![ValidationIssue::new("", e.to_string())])
    }

    fn merge(base: &Self, mine: &Self, theirs: &Self) -> Self {
        let mut merged = theirs.clone();
        for n in &mine.notes {
            if base.text(&n.id) != Some(n.text.as_str()) {
                merged = merged.with(&n.id, &n.text);
            }
        }
        merged
    }
}

/// Few iterations keep the tests fast; the apps use 600 000.
fn setup(crypto: &TestCrypto, id: &str, passphrase: &str) -> (KdfParams, Space<Key>) {
    let kdf = new_kdf_params(crypto, 1000);
    let key = block_on(crypto.derive_key(passphrase, &kdf)).unwrap();
    (kdf, Space { id: id.into(), key })
}

fn read(store: &impl DataStore, path: &str) -> RemoteFile {
    block_on(store.read(path)).unwrap().unwrap()
}

/// Writes text as the newest version, like someone with a token.
fn overwrite(store: &MemoryStore, path: &str, text: &str) -> String {
    let sha = block_on(store.read(path)).unwrap().map(|f| f.sha);
    block_on(store.write(path, text, sha.as_deref(), "")).unwrap()
}

fn load(store: &impl DataStore, crypto: &TestCrypto, space: &Space<Key>, min: u64) -> Result<Synced<Notes>, Error> {
    block_on(load_space::<_, Notes>(store, crypto, space, min)).map(|s| s.expect("file exists"))
}

// Storing a space

#[test]
fn stores_the_document_encrypted_and_reads_it_back() {
    let (crypto, store) = (TestCrypto::new(), MemoryStore::new());
    let (kdf, space) = setup(&crypto, ID, "geheim");
    block_on(create_space(&store, &crypto, &space, &kdf, "Notizen", Notes::of(&["Einkaufen"]), NOW)).unwrap();
    let text = read(&store, &space_path(ID)).text;
    assert!(!text.contains("Einkaufen"));
    assert!(text.contains("\"householdId\": \"0123456789abcdef\""), "the field name of the meal planner stays");
    assert_eq!(load(&store, &crypto, &space, 0).unwrap().document, Notes::of(&["Einkaufen"]));
}

#[test]
fn cannot_be_read_with_a_wrong_passphrase() {
    let (crypto, store) = (TestCrypto::new(), MemoryStore::new());
    let (kdf, space) = setup(&crypto, ID, "geheim");
    block_on(create_space(&store, &crypto, &space, &kdf, "Notizen", Notes::default(), NOW)).unwrap();
    let wrong = Space { id: ID.into(), key: block_on(crypto.derive_key("falsch", &kdf)).unwrap() };
    assert_eq!(load(&store, &crypto, &wrong, 0).unwrap_err(), Error::Decryption);
}

#[test]
fn rejects_a_file_copied_from_another_space() {
    let (crypto, store) = (TestCrypto::new(), MemoryStore::new());
    let (kdf, space) = setup(&crypto, ID, "geheim");
    block_on(create_space(&store, &crypto, &space, &kdf, "Notizen", Notes::default(), NOW)).unwrap();
    let copied = read(&store, &space_path(ID)).text;
    overwrite(&store, &space_path(OTHER), &copied);
    let other = Space { id: OTHER.into(), key: space.key };
    assert!(matches!(load(&store, &crypto, &other, 0), Err(Error::InvalidSpaceFile(_))));
    overwrite(&store, &space_path(OTHER), &copied.replacen(ID, OTHER, 1));
    assert_eq!(load(&store, &crypto, &other, 0).unwrap_err(), Error::Decryption);
}

/// A document of another app does not open, even with the right key.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
struct OtherApp(Notes);

impl SpaceDocument for OtherApp {
    const FILE_FORMAT: &'static str = "other-space";
    const CONTENT_KEY: &'static str = "notes";
    fn validate(value: Value) -> Result<Self, Vec<ValidationIssue>> {
        Notes::validate(value).map(OtherApp)
    }
    fn merge(_: &Self, mine: &Self, _: &Self) -> Self {
        mine.clone()
    }
}

#[test]
fn rejects_the_file_of_another_app() {
    let (crypto, store) = (TestCrypto::new(), MemoryStore::new());
    let (kdf, space) = setup(&crypto, ID, "geheim");
    block_on(create_space(&store, &crypto, &space, &kdf, "Notizen", Notes::default(), NOW)).unwrap();
    let opened = block_on(load_space::<_, OtherApp>(&store, &crypto, &space, 0));
    assert!(matches!(opened, Err(Error::InvalidSpaceFile(_))));
    let text = read(&store, &space_path(ID)).text.replace("notes-space", "other-space");
    overwrite(&store, &space_path(ID), &text);
    let opened = block_on(load_space::<_, OtherApp>(&store, &crypto, &space, 0));
    assert_eq!(opened.unwrap_err(), Error::Decryption, "the format is bound to the ciphertext");
}

#[test]
fn reads_files_without_a_name() {
    let (crypto, store) = (TestCrypto::new(), MemoryStore::new());
    let (kdf, space) = setup(&crypto, ID, "geheim");
    let content = SpaceContent {
        document: Notes::default(),
        name: String::new(),
        saved_at: NOW.into(),
        revision: 1,
        deleted: false,
        members: Vec::new(),
        invited: vec![],
        saved_by: String::new(),
    };
    let file = block_on(encrypt_space(&crypto, &space.key, &kdf, ID, &content)).unwrap();
    overwrite(&store, &space_path(ID), &serialize_space_file(&file));
    assert_eq!(load(&store, &crypto, &space, 0).unwrap().name, "");
}

#[test]
fn a_rename_survives_a_save_from_another_device() {
    let (crypto, store) = (TestCrypto::new(), MemoryStore::new());
    let (kdf, space) = setup(&crypto, ID, "geheim");
    let base = block_on(create_space(&store, &crypto, &space, &kdf, "Alt", Notes::of(&["a"]), NOW)).unwrap();
    block_on(save_space(&store, &crypto, &space, &base, "Neu", base.document.clone(), None, NOW)).unwrap();
    // The other device did not rename: it keeps the new name while merging its change.
    let other = block_on(save_space(&store, &crypto, &space, &base, "Alt", Notes::of(&["a", "b"]), None, NOW)).unwrap();
    assert!(other.merged);
    assert_eq!(load(&store, &crypto, &space, 0).unwrap().name, "Neu");
}

#[test]
fn finds_the_spaces_that_open_with_a_passphrase() {
    let (crypto, store) = (TestCrypto::new(), MemoryStore::new());
    let (kdf, mine) = setup(&crypto, ID, "meine passphrase");
    block_on(create_space(&store, &crypto, &mine, &kdf, "Meins", Notes::default(), NOW)).unwrap();
    let (kdf, other) = setup(&crypto, OTHER, "andere passphrase");
    block_on(create_space(&store, &crypto, &other, &kdf, "Anderes", Notes::default(), NOW)).unwrap();
    overwrite(&store, "households/0123456789abcdef.signing.json", "{}");

    let found = block_on(find_by_passphrase::<_, Notes>(&store, &crypto, "meine passphrase", &[])).unwrap();
    assert_eq!(found.iter().map(|f| (f.space.id.as_str(), f.name.as_str())).collect::<Vec<_>>(), [(ID, "Meins")]);
    let skipped = block_on(find_by_passphrase::<_, Notes>(&store, &crypto, "meine passphrase", &[ID.into()])).unwrap();
    assert!(skipped.is_empty());
    let none = block_on(find_by_passphrase::<_, Notes>(&store, &crypto, "falsch", &[])).unwrap();
    assert!(none.is_empty());
}

#[test]
fn does_not_create_a_space_twice() {
    let (crypto, store) = (TestCrypto::new(), MemoryStore::new());
    let (kdf, space) = setup(&crypto, ID, "geheim");
    block_on(create_space(&store, &crypto, &space, &kdf, "Notizen", Notes::default(), NOW)).unwrap();
    let again = block_on(create_space(&store, &crypto, &space, &kdf, "Notizen", Notes::default(), NOW));
    assert_eq!(again.unwrap_err(), Error::Conflict);
}

#[test]
fn merges_changes_made_on_two_devices_at_the_same_time() {
    let (crypto, store) = (TestCrypto::new(), MemoryStore::new());
    let (kdf, space) = setup(&crypto, ID, "geheim");
    let base = block_on(create_space(&store, &crypto, &space, &kdf, "Notizen", Notes::of(&["a", "b"]), NOW)).unwrap();

    let first = base.document.clone().with("n0", "A");
    block_on(save_space(&store, &crypto, &space, &base, "Notizen", first, None, NOW)).unwrap();
    let second = base.document.clone().with("n1", "B").with("n9", "neu");
    let result = block_on(save_space(&store, &crypto, &space, &base, "Notizen", second, None, NOW)).unwrap();

    assert!(result.merged);
    let latest = load(&store, &crypto, &space, 0).unwrap().document;
    assert_eq!(latest, Notes::of(&["A", "B"]).with("n9", "neu"));
    assert_eq!(store.versions(&space_path(ID)).len(), 3);
}

#[test]
fn keeps_every_version_readable() {
    let (crypto, store) = (TestCrypto::new(), MemoryStore::new());
    let (kdf, space) = setup(&crypto, ID, "geheim");
    let first = block_on(create_space(&store, &crypto, &space, &kdf, "Notizen", Notes::of(&["a"]), NOW)).unwrap();
    block_on(save_space(&store, &crypto, &space, &first, "Notizen", Notes::of(&["a", "b"]), None, NOW)).unwrap();
    let history: Vec<Commit> = block_on(store.history(&space_path(ID), 1)).unwrap();
    let (newest, oldest) = (&history[0], &history[1]);
    let old = block_on(load_version::<_, Notes>(&store, &crypto, &space, &oldest.sha)).unwrap().unwrap();
    assert_eq!(old.document, Notes::of(&["a"]));
    let new = block_on(load_version::<_, Notes>(&store, &crypto, &space, &newest.sha)).unwrap().unwrap();
    assert_eq!(new.document, Notes::of(&["a", "b"]));
}

// Protection against old or forged files

struct ThreeVersions {
    crypto: TestCrypto,
    store: MemoryStore,
    kdf: KdfParams,
    space: Space<Key>,
    versions: [Synced<Notes>; 3],
    texts: Vec<String>,
}

/// Three saves: revisions 1, 2, 3.
fn three_versions() -> ThreeVersions {
    let (crypto, store) = (TestCrypto::new(), MemoryStore::new());
    let (kdf, space) = setup(&crypto, ID, "geheim");
    let v1 = block_on(create_space(&store, &crypto, &space, &kdf, "Notizen", Notes::of(&["a"]), NOW)).unwrap();
    let v2 = block_on(save_space(&store, &crypto, &space, &v1, "Notizen", Notes::of(&["a", "b"]), None, NOW))
        .unwrap()
        .synced;
    let v3 = block_on(save_space(&store, &crypto, &space, &v2, "Notizen", Notes::of(&["a", "b", "c"]), None, NOW))
        .unwrap()
        .synced;
    let texts = store.versions(&space_path(ID)).into_iter().map(|v| v.text).collect();
    ThreeVersions { crypto, store, kdf, space, versions: [v1, v2, v3], texts }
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
    overwrite(&t.store, &space_path(ID), &t.texts[0]);
    let loaded = load(&t.store, &t.crypto, &t.space, t.versions[2].revision);
    assert_eq!(loaded.unwrap_err(), Error::Rollback { found: 1, expected: 3 });
    // Without knowing the newer revision the old file still opens: the check needs what the device has seen.
    assert_eq!(load(&t.store, &t.crypto, &t.space, 0).unwrap().revision, 1);
}

#[test]
fn does_not_merge_an_old_version_written_back_while_saving() {
    let t = three_versions();
    overwrite(&t.store, &space_path(ID), &t.texts[0]);
    let next = t.versions[2].document.clone().with("n9", "neu");
    let saved = block_on(save_space(&t.store, &t.crypto, &t.space, &t.versions[2], "Notizen", next, None, NOW));
    assert!(matches!(saved, Err(Error::Rollback { .. })));
}

#[test]
fn treats_files_from_before_the_counter_as_revision_0() {
    let (crypto, store) = (TestCrypto::new(), MemoryStore::new());
    let (kdf, space) = setup(&crypto, ID, "geheim");
    let text = json!({ "notes": Notes::default(), "savedAt": "" }).to_string();
    let encrypted = block_on(encrypt_text(&crypto, &space.key, &text, &format!("notes-space:v1:{ID}"))).unwrap();
    let legacy = SpaceFile {
        format: "notes-space".into(),
        format_version: 1,
        space_id: ID.into(),
        kdf,
        cipher: Cipher { name: "AES-GCM".into(), iv: encrypted.iv },
        data: encrypted.data,
        name: None,
    };
    overwrite(&store, &space_path(ID), &serialize_space_file(&legacy));
    let loaded = load(&store, &crypto, &space, 0).unwrap();
    assert_eq!(loaded.revision, 0);
}

// The name in plain text in older files

/// As older app versions left the file: with the name in plain text.
fn with_plain_name(store: &MemoryStore, name: &str) {
    let mut raw: Value = serde_json::from_str(&read(store, &space_path(ID)).text).unwrap();
    raw["name"] = name.into();
    overwrite(store, &space_path(ID), &raw.to_string());
}

#[test]
fn the_name_is_only_in_the_encrypted_content() {
    let (crypto, store) = (TestCrypto::new(), MemoryStore::new());
    let (kdf, space) = setup(&crypto, ID, "geheim");
    let created =
        block_on(create_space(&store, &crypto, &space, &kdf, " Haushalt Bern ", Notes::default(), NOW)).unwrap();
    assert!(!created.has_plain_name);
    let text = read(&store, &space_path(ID)).text;
    assert!(!text.contains("Haushalt") && !has_plain_name(&text));
    assert_eq!(load(&store, &crypto, &space, 0).unwrap().name, "Haushalt Bern");
}

#[test]
fn the_next_save_takes_out_a_name_in_plain_text() {
    let (crypto, store) = (TestCrypto::new(), MemoryStore::new());
    let (kdf, space) = setup(&crypto, ID, "geheim");
    block_on(create_space(&store, &crypto, &space, &kdf, "Notizen", Notes::default(), NOW)).unwrap();
    with_plain_name(&store, "Gefälscht");
    let loaded = load(&store, &crypto, &space, 0).unwrap();
    assert_eq!((loaded.name.as_str(), loaded.has_plain_name), ("Notizen", true));
    let document = loaded.document.clone();
    let saved = block_on(save_space(&store, &crypto, &space, &loaded, "Notizen", document, None, NOW)).unwrap();
    assert!(!saved.synced.has_plain_name);
    assert!(!has_plain_name(&read(&store, &space_path(ID)).text));
}

#[test]
fn the_admin_area_takes_out_plain_names_without_touching_the_content() {
    let (crypto, store) = (TestCrypto::new(), MemoryStore::new());
    let (kdf, space) = setup(&crypto, ID, "geheim");
    let base = block_on(create_space(&store, &crypto, &space, &kdf, "Notizen", Notes::of(&["a", "b"]), NOW)).unwrap();
    with_plain_name(&store, "Notizen");
    let file = read(&store, &space_path(ID));
    let base = Synced { sha: file.sha.clone(), ..base };
    block_on(remove_plain_name(&store, ID, &file)).unwrap();
    assert!(!read(&store, &space_path(ID)).text.contains("Notizen"));
    let last = block_on(store.last_change(&space_path(ID))).unwrap().unwrap();
    assert!(only_removed_name(&last.title));
    // A device that had the older file open saves on top of it.
    let saved = block_on(save_space(&store, &crypto, &space, &base, "Notizen", Notes::of(&["a", "b", "c"]), None, NOW))
        .unwrap();
    assert_eq!((saved.synced.document, saved.synced.revision), (Notes::of(&["a", "b", "c"]), 2));
    // Someone saved since: nothing is overwritten.
    assert_eq!(block_on(remove_plain_name(&store, ID, &file)).unwrap_err(), Error::Conflict);
}

#[test]
fn rejects_an_empty_name_in_plain_text() {
    let (crypto, store) = (TestCrypto::new(), MemoryStore::new());
    let (kdf, space) = setup(&crypto, ID, "geheim");
    block_on(create_space(&store, &crypto, &space, &kdf, "Notizen", Notes::default(), NOW)).unwrap();
    with_plain_name(&store, "  ");
    assert!(matches!(load(&store, &crypto, &space, 0), Err(Error::InvalidSpaceFile(_))));
}

#[test]
fn restores_the_newest_genuine_version_after_a_rollback() {
    let t = three_versions();
    let path = space_path(ID);
    overwrite(&t.store, &path, &t.texts[0]);
    let key_for = key_of(t.space.key, t.kdf.salt.clone());
    let found = block_on(find_restorable::<_, Notes, _, _>(&t.store, &t.crypto, ID, key_for)).unwrap().unwrap();
    assert_eq!(found.revision, 3);
    let sha = read(&t.store, &path).sha;
    let restored = block_on(restore_space::<_, Notes>(&t.store, &t.crypto, &found, Some(&sha))).unwrap();
    assert_eq!(restored.document, t.versions[2].document);
    assert_eq!(load(&t.store, &t.crypto, &t.space, 3).unwrap().revision, 3);
}

#[test]
fn ignores_files_made_with_another_passphrase_and_broken_files() {
    let t = three_versions();
    let path = space_path(ID);
    let (intruder_kdf, intruder) = setup(&t.crypto, ID, "fremd");
    let content = SpaceContent {
        document: Notes::default(),
        name: String::new(),
        saved_at: String::new(),
        revision: 99,
        deleted: false,
        members: Vec::new(),
        invited: vec![],
        saved_by: String::new(),
    };
    let forged = block_on(encrypt_space(&t.crypto, &intruder.key, &intruder_kdf, ID, &content)).unwrap();
    overwrite(&t.store, &path, &serialize_space_file(&forged));
    overwrite(&t.store, &path, "{ kaputt");
    let key_for = key_of(t.space.key, t.kdf.salt.clone());
    let found = block_on(find_restorable::<_, Notes, _, _>(&t.store, &t.crypto, ID, key_for)).unwrap().unwrap();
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
    async fn tree(&self, dir: &str) -> Result<Vec<spaces_core::TreeFile>, Error> {
        self.0.tree(dir).await
    }
    async fn remove(&self, path: &str, sha: &str, message: &str) -> Result<(), Error> {
        self.0.remove(path, sha, message).await
    }
    async fn removed(&self, dir: &str) -> Result<Vec<spaces_core::store::RemovedFile>, Error> {
        self.0.removed(dir).await
    }
}

#[test]
fn restores_a_deleted_file_with_the_passphrase_alone() {
    let t = three_versions();
    let crypto = &t.crypto;
    let derive = |kdf: KdfParams| async move { crypto.derive_key("geheim", &kdf).await.map(Some) };
    let found = block_on(find_restorable::<_, Notes, _, _>(&Deleted(&t.store), crypto, ID, derive)).unwrap().unwrap();
    assert_eq!(found.revision, 3);
    let sha = read(&t.store, &space_path(ID)).sha;
    let restored = block_on(restore_space::<_, Notes>(&t.store, crypto, &found, Some(&sha))).unwrap();
    assert_eq!(restored.document, t.versions[2].document);
}

#[test]
fn finds_nothing_with_a_wrong_passphrase() {
    let t = three_versions();
    let crypto = &t.crypto;
    let derive = |kdf: KdfParams| async move { crypto.derive_key("falsch", &kdf).await.map(Some) };
    assert!(block_on(find_restorable::<_, Notes, _, _>(&t.store, crypto, ID, derive)).unwrap().is_none());
}

// Deleting a space

#[test]
fn deleting_removes_the_file_and_marks_it_as_deleted_on_purpose() {
    let t = three_versions();
    block_on(delete_space(&t.store, &t.crypto, &t.space, &t.versions[2], NOW)).unwrap();
    assert!(block_on(t.store.read(&space_path(ID))).unwrap().is_none());
    assert!(block_on(t.store.list("households")).unwrap().is_empty());
    assert!(block_on(deleted_on_purpose::<_, Notes>(&t.store, &t.crypto, &t.space)).unwrap());
    // Without the key nobody can tell, nor fake it.
    let (_, stranger) = setup(&t.crypto, ID, "fremd");
    assert!(!block_on(deleted_on_purpose::<_, Notes>(&t.store, &t.crypto, &stranger)).unwrap());
}

#[test]
fn a_file_removed_by_someone_else_was_not_deleted_on_purpose() {
    let t = three_versions();
    let sha = read(&t.store, &space_path(ID)).sha;
    block_on(t.store.remove(&space_path(ID), &sha, "")).unwrap();
    assert!(!block_on(deleted_on_purpose::<_, Notes>(&t.store, &t.crypto, &t.space)).unwrap());
}

#[test]
fn deleting_works_after_a_save_elsewhere() {
    let t = three_versions();
    let next = t.versions[2].document.clone().with("n9", "neu");
    block_on(save_space(&t.store, &t.crypto, &t.space, &t.versions[2], "Notizen", next, None, NOW)).unwrap();
    block_on(delete_space(&t.store, &t.crypto, &t.space, &t.versions[2], NOW)).unwrap();
    assert!(block_on(t.store.read(&space_path(ID))).unwrap().is_none());
}

#[test]
fn a_version_marked_as_deleted_does_not_open() {
    let t = three_versions();
    let path = space_path(ID);
    let content = SpaceContent {
        document: Notes::default(),
        name: "Notizen".into(),
        saved_at: NOW.into(),
        revision: 4,
        deleted: true,
        members: Vec::new(),
        invited: vec![],
        saved_by: String::new(),
    };
    let marked = block_on(encrypt_space(&t.crypto, &t.space.key, &t.kdf, ID, &content)).unwrap();
    overwrite(&t.store, &path, &serialize_space_file(&marked));
    assert_eq!(load(&t.store, &t.crypto, &t.space, 0).unwrap_err(), Error::Deleted);
}

#[test]
fn a_deleted_space_can_be_brought_back_from_the_history() {
    let t = three_versions();
    block_on(delete_space(&t.store, &t.crypto, &t.space, &t.versions[2], NOW)).unwrap();
    let key_for = key_of(t.space.key, t.kdf.salt.clone());
    let found = block_on(find_restorable::<_, Notes, _, _>(&t.store, &t.crypto, ID, key_for)).unwrap().unwrap();
    assert_eq!(found.revision, 3);
    let restored = block_on(restore_space::<_, Notes>(&t.store, &t.crypto, &found, None)).unwrap();
    assert_eq!(restored.document, t.versions[2].document);
    assert_eq!(restored.name, "Notizen");
}

// Links

#[test]
fn space_ids_and_url_safe_invite_data() {
    let crypto = TestCrypto::new();
    let id = crypto.random_hex(8);
    assert!(id.len() == 16 && id.chars().all(|c| matches!(c, '0'..='9' | 'a'..='f')));
    let text = json!({ "h": id, "t": "github_pat_ÄÖ+/=" }).to_string();
    assert_eq!(from_base64_url(&to_base64_url(&text)).as_deref(), Some(text.as_str()));
    assert!(to_base64_url(&text).chars().all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-'));
}

#[test]
fn requests_travel_as_links() {
    let link = request_link(
        &SpaceRequest { name: " WG Bern ".into(), message: "Hallo, hier ist Anna 👋".into() },
        "https://example.org/app/",
    );
    assert!(link.starts_with("https://example.org/app/#request="));
    assert_eq!(
        parse_request(&link),
        Some(SpaceRequest { name: "WG Bern".into(), message: "Hallo, hier ist Anna 👋".into() })
    );
    assert_eq!(parse_request("https://example.org/app/#join=abc"), None);
}

#[test]
fn access_links_carry_the_token() {
    let grant = AccessGrant { token: "github_pat_123".into(), ..AccessGrant::default() };
    let link = access_link(&grant, "https://example.org/budget/");
    assert!(link.starts_with("https://example.org/budget/#access="));
    assert_eq!(parse_access(&link), Some(grant.clone()));
    assert_eq!(parse_access(&link["https://example.org/budget/".len()..]), Some(grant));
    assert_eq!(parse_access("https://example.org/#join=abc"), None);
}

#[test]
fn access_links_may_carry_expiry_and_person() {
    let grant =
        AccessGrant { token: "github_pat_123".into(), expires: Some("2027-03-01".into()), name: Some(" Anna ".into()) };
    let parsed = parse_access(&access_link(&grant, "")).unwrap();
    assert_eq!((parsed.expires.as_deref(), parsed.name.as_deref()), (Some("2027-03-01"), Some("Anna")));
    // A date that is not one is left out rather than breaking the link.
    let odd = AccessGrant { expires: Some("bald".into()), name: Some("  ".into()), ..grant };
    let parsed = parse_access(&access_link(&odd, "")).unwrap();
    assert_eq!((parsed.expires, parsed.name), (None, None));
}

#[test]
fn a_new_token_replaces_the_old_ones_of_all_spaces() {
    let known = |id: &str, token: &str| KnownSpace { id: id.repeat(16), token: token.into(), label: "x".into() };
    let mut list = SpaceList { active: Some("b".repeat(16)), spaces: vec![known("a", "alt"), known("b", "neu")] };
    assert!(list.use_token("neu"));
    assert_eq!(list.spaces, [known("a", "neu"), known("b", "neu")]);
    assert_eq!(list.active, Some("b".repeat(16)));
    assert!(!list.use_token("neu"));
}

#[test]
fn days_until_a_token_expires() {
    assert_eq!(days_until("2027-03-01", "2027-02-27"), Some(2));
    assert_eq!(days_until("2027-01-01", "2026-12-31"), Some(1));
    assert_eq!(days_until("2026-12-01", "2026-12-18"), Some(-17));
}

#[test]
fn commits_tell_who_saved() {
    let message = sign_message("Budget 92caa759 gespeichert", " Anna ");
    assert_eq!(message, "Budget 92caa759 gespeichert\n\nVon: Anna");
    assert_eq!(message_author(&message), "Anna");
    assert_eq!(sign_message("x", " "), "x");
    assert_eq!(message_author("x"), "");
    assert_eq!(message_author(&sign_message("x", "A\nVon: B")), "AVon: B");
    let store = MemoryStore::new();
    block_on(store.write("a.json", "{}", None, &message)).unwrap();
    assert_eq!(block_on(store.history("a.json", 1)).unwrap()[0].author, "Anna");
}

#[test]
fn broken_requests_are_no_requests() {
    assert_eq!(parse_request("#request=kaputt"), None);
    assert_eq!(parse_request(&request_link(&SpaceRequest { name: "   ".into(), message: String::new() }, "")), None);
    assert_eq!(parse_request(&request_link(&SpaceRequest { name: "x".repeat(101), message: String::new() }, "")), None);
}

#[test]
fn links_with_a_key_are_recognized_as_old() {
    assert!(is_old_invite("https://example.org/budget/#join=eyJoIjoi"));
    assert!(!is_old_invite("https://example.org/budget/#einladung"));
}

#[test]
fn version_groups_put_saves_close_together_into_one_session() {
    let at =
        |sha: &str, time: &str| Commit { sha: sha.into(), date: format!("2026-12-13T{time}:00Z"), ..Commit::default() };
    let commits =
        [at("f", "19:15"), at("e", "19:14"), at("d", "18:54"), at("c", "18:53"), at("b", "18:47"), at("a", "18:20")];
    let groups: Vec<(String, usize)> =
        group_commits(&commits, SESSION_GAP_MS).iter().map(|g| (g.latest().sha.clone(), g.commits.len())).collect();
    assert_eq!(groups, [("f".into(), 2), ("d".into(), 3), ("a".into(), 1)]);
    let undated = [Commit { sha: "b".into(), ..Commit::default() }, Commit { sha: "a".into(), ..Commit::default() }];
    assert_eq!(group_commits(&undated, SESSION_GAP_MS).len(), 2);
}

// The spaces of a device

fn access(id: &str, token: &str) -> DeviceAccess {
    DeviceAccess { space_id: id.into(), token: token.into() }
}

#[test]
fn a_device_logged_in_to_one_space_keeps_it_as_the_first_of_its_list() {
    // Exactly what earlier versions stored under `<app>:access`.
    let legacy = r#"{"householdId":"0123456789abcdef","token":"github_pat_1"}"#;
    let list = SpaceList::load(None, Some(legacy));
    assert_eq!(
        list,
        SpaceList {
            spaces: vec![KnownSpace { id: ID.into(), token: "github_pat_1".into(), label: String::new() }],
            active: Some(ID.into()),
        }
    );
    assert_eq!(SpaceList::load(None, Some(r#"{"householdId":"kaputt","token":"x"}"#)), SpaceList::default());
    assert_eq!(SpaceList::load(None, None), SpaceList::default());
}

#[test]
fn a_stored_list_wins_over_the_old_single_access() {
    let mut list = SpaceList::default();
    list.add(&access(OTHER, "t2"));
    let legacy = r#"{"householdId":"0123456789abcdef","token":"github_pat_1"}"#;
    assert_eq!(SpaceList::load(Some(&list.to_json()), Some(legacy)), list);
}

#[test]
fn invitations_add_spaces_instead_of_replacing_them() {
    let mut list = SpaceList::default();
    list.add(&access(ID, "t1"));
    assert!(list.set_label(ID, "Mein Budget"));
    list.add(&access(OTHER, "t2"));
    assert_eq!(list.active().unwrap().id, OTHER);
    assert_eq!(list.spaces.len(), 2);

    // The same space again: new token, same place and label.
    list.add(&access(ID, "t3"));
    assert_eq!(list.spaces[0], KnownSpace { id: ID.into(), token: "t3".into(), label: "Mein Budget".into() });
    assert_eq!(list.active().unwrap().id, ID);
}

#[test]
fn switching_and_leaving_spaces() {
    let mut list = SpaceList::default();
    list.add(&access(ID, "t1"));
    list.add(&access(OTHER, "t2"));
    assert!(list.activate(ID));
    assert!(!list.activate("aaaaaaaaaaaaaaaa"));
    assert_eq!(list.active().unwrap().id, ID);

    // Leaving the open space opens the next one; leaving another keeps the open one.
    list.remove(ID);
    assert_eq!(list.active().unwrap().id, OTHER);
    list.add(&access(ID, "t1"));
    list.remove(OTHER);
    assert_eq!(list.active().unwrap().id, ID);
    list.remove(ID);
    assert_eq!(list, SpaceList::default());
}

#[test]
fn a_damaged_list_is_cleaned_up() {
    let text = json!({
        "spaces": [
            { "id": ID, "token": "t1" },
            { "id": ID, "token": "t2" },
            { "id": "kaputt", "token": "t3" },
            { "id": OTHER, "token": "" },
        ],
        "active": "aaaaaaaaaaaaaaaa",
    })
    .to_string();
    let list = SpaceList::load(Some(&text), None);
    assert_eq!(list.spaces, [KnownSpace { id: ID.into(), token: "t1".into(), label: String::new() }]);
    assert_eq!(list.active.as_deref(), Some(ID));
}

// The copy on the device for working without a connection

#[test]
fn the_offline_copy_opens_with_the_key_and_keeps_the_draft() {
    use spaces_core::offline::{Pending, make_copy, open_copy};
    let (crypto, store) = (TestCrypto::new(), MemoryStore::new());
    let (kdf, space) = setup(&crypto, ID, "geheim");
    let synced = block_on(create_space(&store, &crypto, &space, &kdf, "Notizen", Notes::of(&["a"]), NOW)).unwrap();
    let draft =
        Pending { document: synced.document.clone().with("n0", "offline"), name: "Neu".into(), edit: stamp(LATER) };

    let copy = block_on(make_copy(&crypto, &space, &synced, Some(&draft))).unwrap();
    assert!(!copy.synced.contains("Notizen") && !copy.draft.as_ref().unwrap().contains("offline"));

    let (opened, pending) = block_on(open_copy::<_, Notes>(&crypto, &space, &copy, synced.revision)).unwrap();
    assert_eq!(opened, synced);
    assert_eq!(pending, Some(draft));

    let (_, wrong) = setup(&crypto, ID, "falsch");
    assert_eq!(block_on(open_copy::<_, Notes>(&crypto, &wrong, &copy, 0)).unwrap_err(), Error::Decryption);
    assert!(matches!(
        block_on(open_copy::<_, Notes>(&crypto, &space, &copy, synced.revision + 1)),
        Err(Error::Rollback { .. })
    ));
}

#[test]
fn offline_edits_are_merged_with_what_others_saved_meanwhile() {
    use spaces_core::offline::{Pending, reapply};
    let (crypto, store) = (TestCrypto::new(), MemoryStore::new());
    let (kdf, space) = setup(&crypto, ID, "geheim");
    let base = block_on(create_space(&store, &crypto, &space, &kdf, "Notizen", Notes::of(&["a", "b"]), NOW)).unwrap();
    let offline =
        Pending { document: base.document.clone().with("n0", "A"), name: "Notizen".into(), edit: stamp(LATER) };
    let reapply =
        |pending, current: &Synced<Notes>| block_on(reapply(&store, &crypto, &space, &base, pending, current)).unwrap();

    // Nobody else saved: the edits stay as they are.
    assert_eq!(reapply(offline.clone(), &base), offline);

    let other = base.document.clone().with("n1", "B");
    let current = block_on(save_space(&store, &crypto, &space, &base, "Umbenannt", other, None, NOW)).unwrap().synced;
    let merged = reapply(offline, &current);
    assert_eq!(merged.document, Notes::of(&["A", "B"]));
    assert_eq!(merged.name, "Umbenannt");
}

/// A device edits note 0 and closes before the answer to its save arrives; its
/// copy still holds the edit as not sent. Returns the state it started from,
/// the copy and what it saved.
fn closed_while_saving(
    crypto: &TestCrypto,
    store: &MemoryStore,
    space: &Space<Key>,
    kdf: &KdfParams,
) -> (spaces_core::offline::OfflineCopy, Synced<Notes>, Synced<Notes>) {
    use spaces_core::offline::{Pending, make_copy};
    let base = block_on(create_space(store, crypto, space, kdf, "Notizen", Notes::of(&["alt", "b"]), NOW)).unwrap();
    let edited = base.document.clone().with("n0", "erste");
    let draft = Pending { document: edited.clone(), name: "Notizen".into(), edit: stamp(LATER) };
    let copy = block_on(make_copy(crypto, space, &base, Some(&draft))).unwrap();
    let saved =
        block_on(save_space_with(store, crypto, space, &base, "Notizen", edited, None, &stamp(LATER), LATER)).unwrap();
    (copy, base, saved.synced)
}

#[test]
fn edits_that_were_sent_after_all_do_not_overwrite_newer_ones() {
    use spaces_core::offline::{open_copy, reapply};
    let (crypto, store) = (TestCrypto::new(), MemoryStore::new());
    let (kdf, space) = setup(&crypto, ID, "geheim");
    let (copy, _, saved) = closed_while_saving(&crypto, &store, &space, &kdf);
    let (base, pending) = block_on(open_copy::<_, Notes>(&crypto, &space, &copy, 0)).unwrap();
    let pending = pending.unwrap();
    let reapply = |current: &Synced<Notes>| {
        block_on(reapply(&store, &crypto, &space, &base, pending.clone(), current)).unwrap().document
    };
    assert_eq!(reapply(&saved), saved.document);

    // Another device puts the old value back: only the history tells that this is newer.
    let other = saved.document.clone().with("n0", "alt");
    let current =
        block_on(save_space(&store, &crypto, &space, &saved, "Notizen", other.clone(), None, EVENING)).unwrap();
    assert_eq!(reapply(&current.synced), other);
    let other = other.with("n1", "B");
    let current =
        block_on(save_space(&store, &crypto, &space, &current.synced, "Notizen", other.clone(), None, EVENING))
            .unwrap();
    assert_eq!(reapply(&current.synced), other);
}

#[test]
fn a_save_without_an_answer_is_not_repeated() {
    let (crypto, store) = (TestCrypto::new(), MemoryStore::new());
    let (kdf, space) = setup(&crypto, ID, "geheim");
    let (_, base, saved) = closed_while_saving(&crypto, &store, &space, &kdf);
    let versions = || store.versions(&space_path(ID)).len();
    let before = versions();
    let save = |document: Notes, at: &str| {
        block_on(save_space_with(&store, &crypto, &space, &base, "Notizen", document, None, &stamp(at), at)).unwrap()
    };

    // Tried again: it is there already, so no new version.
    let again = save(saved.document.clone(), LATER);
    assert_eq!((again.synced, again.merged, versions()), (saved.clone(), false, before));

    // Someone else changes the note, this device meanwhile only the other one.
    let other = saved.document.clone().with("n0", "neuer");
    block_on(save_space(&store, &crypto, &space, &saved, "Notizen", other, None, EVENING)).unwrap();
    let result = save(saved.document.clone().with("n1", "B"), EVENING);
    assert_eq!(result.synced.document, Notes::of(&["neuer", "B"]));
}

#[test]
fn the_newer_of_two_edits_counts_whichever_device_saves_last() {
    let (crypto, store) = (TestCrypto::new(), MemoryStore::new());
    let (kdf, space) = setup(&crypto, ID, "geheim");
    let base = block_on(create_space(&store, &crypto, &space, &kdf, "Notizen", Notes::of(&["a", "b"]), NOW)).unwrap();
    let other = base.document.clone().with("n0", "abends");
    block_on(save_space(&store, &crypto, &space, &base, "Abends", other, None, EVENING)).unwrap();
    let save = |document: Notes, name: &str, at: &str| {
        let (edit, now) = (stamp(at), "2026-12-14T08:00:00.000Z");
        block_on(save_space_with(&store, &crypto, &space, &base, name, document, None, &edit, now)).unwrap().synced
    };

    // Never sent before, but older: only what nobody else changed is taken from it.
    let stale = save(base.document.clone().with("n0", "mittags").with("n1", "B"), "Mittags", LATER);
    assert_eq!((stale.document, stale.name.as_str()), (Notes::of(&["abends", "B"]), "Abends"));
    let newer = save(base.document.clone().with("n0", "heute"), "Heute", "2026-12-14T08:00:00.000Z");
    assert_eq!((newer.document, newer.name.as_str()), (Notes::of(&["heute", "B"]), "Heute"));
}

// Building blocks for merging

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
struct Dish {
    id: String,
    name: String,
    photo: Option<String>,
    tags: Vec<String>,
}

fn dish(id: &str, name: &str) -> Dish {
    Dish { id: id.into(), name: name.into(), photo: None, tags: vec![] }
}

#[test]
fn merges_the_fields_both_sides_changed() {
    use spaces_core::merge::merge_fields;
    let base = dish("d1", "Pasta");
    let mine = Dish { tags: vec!["vegi".into()], ..base.clone() };
    let theirs = Dish { photo: Some("p1".into()), name: "Pasta al forno".into(), ..base.clone() };
    let merged = merge_fields(&base, &mine, &theirs);
    assert_eq!(
        merged,
        Dish { id: "d1".into(), name: "Pasta al forno".into(), photo: Some("p1".into()), tags: vec!["vegi".into()] }
    );

    // The same field on both sides: mine.
    let mine = Dish { name: "Meine Pasta".into(), ..base.clone() };
    assert_eq!(merge_fields(&base, &mine, &theirs).name, "Meine Pasta");
    // Unset on one side counts as a change.
    let with_photo = Dish { photo: Some("p0".into()), ..base.clone() };
    let removed = Dish { photo: None, ..with_photo.clone() };
    assert_eq!(merge_fields(&with_photo, &with_photo, &removed).photo, None);
}

#[test]
fn merges_lists_by_key_and_keeps_edits_over_deletions() {
    use spaces_core::merge::{merge_keyed, pick_fields};
    let base = vec![dish("d1", "Pasta"), dish("d2", "Suppe")];
    let mut mine = base.clone();
    mine[0].tags = vec!["schnell".into()];
    mine.push(dish("d3", "Curry"));
    let mut theirs = vec![base[0].clone()];
    theirs[0].name = "Pasta al forno".into();
    let merged = merge_keyed(&base, &mine, &theirs, |d| d.id.clone(), pick_fields);
    assert_eq!(merged.iter().map(|d| d.id.as_str()).collect::<Vec<_>>(), ["d1", "d3"]);
    assert_eq!((merged[0].name.as_str(), merged[0].tags.len()), ("Pasta al forno", 1));

    // Changed here, removed there: the change stays.
    let mut edited = base.clone();
    edited[1].name = "Kürbissuppe".into();
    let merged = merge_keyed(&base, &edited, &theirs, |d| d.id.clone(), pick_fields);
    assert!(merged.iter().any(|d| d.name == "Kürbissuppe"));
}

#[test]
fn the_admin_brings_back_a_deleted_space_as_it_was_before_deleting() {
    use spaces_core::restore::{find_removed, restore_removed};
    let t = three_versions();
    block_on(delete_space(&t.store, &t.crypto, &t.space, &t.versions[2], NOW)).unwrap();
    let removed = block_on(find_removed(&t.store, "households")).unwrap();
    assert_eq!(removed.len(), 1);
    assert_eq!(removed[0].name, format!("{ID}.json"));
    // Not the version marked as deleted, but the last one before it.
    assert_eq!(removed[0].text, t.texts[2]);
    block_on(restore_removed(&t.store, &removed[0])).unwrap();
    let back = load(&t.store, &t.crypto, &t.space, 0).unwrap();
    assert_eq!(back.revision, 3);
    assert_eq!(back.name, "Notizen");
    assert!(!block_on(deleted_on_purpose::<_, Notes>(&t.store, &t.crypto, &t.space)).unwrap());
    assert!(block_on(find_removed(&t.store, "households")).unwrap().is_empty());
    // Bringing it back twice does not overwrite it.
    assert_eq!(block_on(restore_removed(&t.store, &removed[0])).unwrap_err(), Error::Conflict);
}

#[test]
fn the_admin_brings_back_a_file_removed_by_someone_else() {
    use spaces_core::restore::{find_removed, restore_removed};
    let t = three_versions();
    let sha = read(&t.store, &space_path(ID)).sha;
    block_on(t.store.remove(&space_path(ID), &sha, "weg damit")).unwrap();
    let removed = block_on(find_removed(&t.store, "households")).unwrap();
    assert_eq!(removed[0].removed.title, "weg damit");
    block_on(restore_removed(&t.store, &removed[0])).unwrap();
    assert_eq!(load(&t.store, &t.crypto, &t.space, 3).unwrap().revision, 3);
}

#[test]
fn swiss_dates_are_read_and_written() {
    use spaces_core::dates::{format_swiss_date, parse_swiss_date};
    assert_eq!(parse_swiss_date("1.3.2027").as_deref(), Some("2027-03-01"));
    assert_eq!(parse_swiss_date(" 01.03.27 ").as_deref(), Some("2027-03-01"));
    assert_eq!(parse_swiss_date("29.2.2028").as_deref(), Some("2028-02-29"));
    assert_eq!(parse_swiss_date("31.12.2026.").as_deref(), Some("2026-12-31"));
    for wrong in ["", "29.2.2027", "3/1/2027", "2027-03-01", "1.13.2027", "1.3.202", "a.3.2027", "1.3"] {
        assert_eq!(parse_swiss_date(wrong), None, "{wrong}");
    }
    assert_eq!(format_swiss_date("2027-03-01"), "01.03.2027");
    assert_eq!(format_swiss_date("bald"), "bald");
}

// Random keys, members and a new key

fn random_space(crypto: &TestCrypto, id: &str) -> (KdfParams, Space<Key>, Vec<u8>) {
    let (raw, key) = block_on(new_random_key(crypto)).unwrap();
    (random_key_params(crypto), Space { id: id.into(), key }, raw)
}

fn member(id: &str, name: &str) -> Member {
    Member { id: id.into(), name: name.into(), key: None, picture: None }
}

#[test]
fn a_space_with_a_random_key_opens_with_no_passphrase() {
    let (crypto, store) = (TestCrypto::new(), MemoryStore::new());
    let (kdf, space, _) = random_space(&crypto, ID);
    block_on(create_space(&store, &crypto, &space, &kdf, "Privat", Notes::of(&["x"]), NOW)).unwrap();
    let text = read(&store, &space_path(ID)).text;
    assert!(text.contains("\"random\": true"));
    assert_eq!(load(&store, &crypto, &space, 0).unwrap().document, Notes::of(&["x"]));
    let found = block_on(find_by_passphrase::<_, Notes>(&store, &crypto, "", &[])).unwrap();
    assert!(found.is_empty());
}

/// A device that opens a space from its copy looks for what is new. It must not take its own
/// last save, whose answer it never got, for a change made elsewhere.
#[test]
fn only_what_others_changed_counts_as_changed_elsewhere() {
    let (store, crypto) = (MemoryStore::default(), TestCrypto::default());
    let kdf = random_key_params(&crypto);
    let space = Space { id: ID.to_owned(), key: [7; 32] };
    let base = block_on(create_space(&store, &crypto, &space, &kdf, "Notizen", Notes::of(&["a"]), NOW)).unwrap();
    let mine = stamp(LATER);
    let save = |base: &Synced<Notes>, texts: &[&str], edit: &EditStamp| {
        block_on(save_space_with(&store, &crypto, &space, base, "Notizen", Notes::of(texts), None, edit, LATER))
            .unwrap()
            .synced
    };
    let elsewhere = |before: &Synced<Notes>| {
        let latest = block_on(load_space(&store, &crypto, &space, 0)).unwrap().unwrap();
        changed_elsewhere(before, &latest, |editor| editor == mine.editor)
    };
    assert!(!elsewhere(&base));

    // Saved while the app was being closed: the copy still has the state before.
    let own = save(&base, &["a", "b"], &mine);
    assert!(!elsewhere(&base));

    // Someone was invited: nothing to see in the document.
    let invited = block_on(change_people::<_, Notes>(&store, &crypto, &space, 0, LATER, |members, _| {
        members.push(Member { id: "0011223344556677".into(), name: "berta".into(), key: None, picture: None });
        Ok(())
    }))
    .unwrap();
    assert!(!elsewhere(&own));

    // Another device, and this one again on top: the first change still came from elsewhere.
    let other = EditStamp { editor: "00000000000000bb".into(), at: LATER.into() };
    let theirs = save(&invited, &["a", "b", "c"], &other);
    assert!(elsewhere(&invited));
    save(&theirs, &["a", "b", "c", "d"], &mine);
    assert!(elsewhere(&invited));
    assert!(!elsewhere(&theirs));
}

#[test]
fn members_are_kept_and_merged() {
    let (crypto, store) = (TestCrypto::new(), MemoryStore::new());
    let (kdf, space, _) = random_space(&crypto, ID);
    let anna = member("aaaaaaaaaaaaaaaa", "anna");
    let base =
        block_on(create_space_with(&store, &crypto, &space, &kdf, "WG", Notes::default(), vec![anna.clone()], NOW))
            .unwrap();
    assert_eq!(base.members, std::slice::from_ref(&anna));
    assert_eq!(with_member(&base.members, &anna), None);

    // Berta joins while Anna edits: both changes stay.
    let berta = member("bbbbbbbbbbbbbbbb", "berta");
    block_on(save_space(&store, &crypto, &space, &base, "WG", Notes::default(), Some(&berta), NOW)).unwrap();
    block_on(save_space(&store, &crypto, &space, &base, "WG", Notes::of(&["a"]), None, NOW)).unwrap();
    let latest = load(&store, &crypto, &space, 0).unwrap();
    assert_eq!(latest.members.iter().map(|m| m.name.as_str()).collect::<Vec<_>>(), ["anna", "berta"]);
    assert_eq!(latest.document, Notes::of(&["a"]));

    // A new username replaces the old one.
    let renamed = with_member(&latest.members, &member("bbbbbbbbbbbbbbbb", "berta.b")).unwrap();
    assert_eq!(renamed.iter().map(|m| m.name.as_str()).collect::<Vec<_>>(), ["anna", "berta.b"]);
}

#[test]
fn only_a_space_with_others_in_it_can_be_left() {
    let (crypto, store) = (TestCrypto::new(), MemoryStore::new());
    let (kdf, space, _) = random_space(&crypto, ID);
    let (anna, berta) = (member("aaaaaaaaaaaaaaaa", "anna"), member("bbbbbbbbbbbbbbbb", "berta"));
    let members = vec![anna.clone(), berta.clone()];
    let base =
        block_on(create_space_with(&store, &crypto, &space, &kdf, "WG", Notes::of(&["a"]), members, NOW)).unwrap();
    assert!(!is_alone(&base.members, Some(&anna)));

    let leave = |me: &Member| block_on(leave_space::<_, Notes>(&store, &crypto, &space, base.revision, me, NOW));
    leave(&berta).unwrap();
    // Anna saves on top of the version before: Berta stays out, nothing else is lost.
    block_on(save_space(&store, &crypto, &space, &base, "WG", Notes::of(&["a", "b"]), None, NOW)).unwrap();
    let latest = load(&store, &crypto, &space, 0).unwrap();
    assert_eq!(latest.members, std::slice::from_ref(&anna));
    assert_eq!(latest.document, Notes::of(&["a", "b"]));

    // Now Anna is the last one, also if her device still showed both.
    assert!(is_alone(&latest.members, Some(&anna)));
    assert_eq!(leave(&anna).unwrap_err(), Error::LastMember);
    assert_eq!(load(&store, &crypto, &space, 0).unwrap().revision, latest.revision);
    // Without knowing who asks, one entry or none counts as alone.
    assert!(is_alone(&[], None) && is_alone(&latest.members, None) && !is_alone(&base.members, None));
}

#[test]
fn a_new_key_locks_out_the_old_one() {
    let (crypto, store) = (TestCrypto::new(), MemoryStore::new());
    let (kdf, space, _) = random_space(&crypto, ID);
    let members = vec![member("aaaaaaaaaaaaaaaa", "anna"), member("bbbbbbbbbbbbbbbb", "berta")];
    let base =
        block_on(create_space_with(&store, &crypto, &space, &kdf, "WG", Notes::of(&["a"]), members, NOW)).unwrap();

    let (_, new_key) = block_on(new_random_key(&crypto)).unwrap();
    let new_kdf = random_key_params(&crypto);
    let anna = vec![member("aaaaaaaaaaaaaaaa", "anna")];
    let (next, synced) =
        block_on(rekey_space(&store, &crypto, &space, &base, new_key, &new_kdf, anna.clone(), vec![], NOW)).unwrap();
    assert_eq!(synced.members.len(), 1);
    assert_eq!(synced.kdf.salt, new_kdf.salt);
    assert_eq!(synced.revision, base.revision + 1);
    assert_eq!(load(&store, &crypto, &next, 0).unwrap().document, Notes::of(&["a"]));
    assert_eq!(load(&store, &crypto, &space, 0).unwrap_err(), Error::Decryption);
    // Based on an old version: someone saved meanwhile.
    let (_, other_key) = block_on(new_random_key(&crypto)).unwrap();
    let stale = block_on(rekey_space(&store, &crypto, &next, &base, other_key, &new_kdf, anna, vec![], NOW));
    assert_eq!(stale.unwrap_err(), Error::Conflict);
}

#[test]
fn a_copy_gets_a_name_that_is_free() {
    let taken = |names: &[&str]| names.iter().map(|n| (*n).to_owned()).collect::<Vec<_>>();
    assert_eq!(copy_name("Budget 2027", &taken(&["Budget 2027"])), "Budget 2027 (Kopie)");
    assert_eq!(copy_name("Budget", &taken(&["Budget", "Budget (Kopie)"])), "Budget (Kopie 2)");
    assert_eq!(copy_name("Budget (Kopie)", &taken(&["Budget", "Budget (Kopie)"])), "Budget (Kopie 2)");
    assert_eq!(copy_name("Budget (Kopie 2)", &taken(&["Budget (Kopie)", "Budget (Kopie 2)"])), "Budget (Kopie 3)");
    assert_eq!(copy_name("Ferien (Kopien)", &[]), "Ferien (Kopien) (Kopie)");
    assert_eq!(copy_name("", &[]), "(Kopie)");
    let long = copy_name(&"ä".repeat(MAX_NAME), &[]);
    assert_eq!(long.chars().count(), MAX_NAME);
    assert!(long.ends_with(" (Kopie)"));
}

#[test]
fn lists_are_read_several_at_a_time_in_order() {
    use std::cell::Cell;
    use std::task::Poll;
    let (now, most) = (Cell::new(0), Cell::new(0));
    let read = |n: usize| {
        let (now, most) = (&now, &most);
        async move {
            now.set(now.get() + 1);
            most.set(most.get().max(now.get()));
            // Waits as for an answer, the first ones longest.
            let mut rounds = 30 - n;
            std::future::poll_fn(|cx| {
                if rounds == 0 {
                    return Poll::Ready(());
                }
                rounds -= 1;
                cx.waker().wake_by_ref();
                Poll::Pending
            })
            .await;
            now.set(now.get() - 1);
            if n == 25 { Err(Error::Offline) } else { Ok(n) }
        }
    };
    assert_eq!(block_on(spaces_core::store::read_all(0..20, read)).unwrap(), (0..20).collect::<Vec<_>>());
    assert_eq!(most.get(), 6);
    assert_eq!(block_on(spaces_core::store::read_all(0..30, read)), Err(Error::Offline));
}

/// A number that has to stay below 10 and, for the copy, may be half-typed.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
struct Counted {
    a: f64,
    b: f64,
}

impl SpaceDocument for Counted {
    const FILE_FORMAT: &'static str = "counted";
    const CONTENT_KEY: &'static str = "counted";
    fn validate(value: Value) -> Result<Self, Vec<ValidationIssue>> {
        let read: Self = serde_json::from_value(value).map_err(|e| vec![ValidationIssue::new("", e.to_string())])?;
        if read.a + read.b < 10.0 { Ok(read) } else { Err(vec![ValidationIssue::new("", "zu viel")]) }
    }
    fn merge(base: &Self, mine: &Self, theirs: &Self) -> Self {
        spaces_core::merge::merge_fields(base, mine, theirs)
    }
}

/// The same document in a newer version of the app.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(transparent)]
struct NewerCounted(Counted);

impl SpaceDocument for NewerCounted {
    const FILE_FORMAT: &'static str = "counted";
    const CONTENT_KEY: &'static str = "counted";
    const VERSION: u64 = 3;
    fn validate(value: Value) -> Result<Self, Vec<ValidationIssue>> {
        Counted::validate(value).map(NewerCounted)
    }
    fn merge(base: &Self, mine: &Self, theirs: &Self) -> Self {
        NewerCounted(Counted::merge(&base.0, &mine.0, &theirs.0))
    }
}

const COUNTED: Counted = Counted { a: 1.0, b: 1.0 };
const COUNTED_ID: &str = "0123456789abcdef";

#[test]
fn what_does_not_fit_together_is_never_saved() {
    let (store, crypto) = (MemoryStore::new(), TestCrypto::new());
    let (kdf, space) = setup(&crypto, COUNTED_ID, "x");
    let base = block_on(create_space(&store, &crypto, &space, &kdf, "N", COUNTED, "2026-01-01")).unwrap();
    let save = |doc: Counted| block_on(save_space(&store, &crypto, &space, &base, "N", doc, None, "2026-01-02"));
    assert!(save(Counted { a: 8.0, b: 1.0 }).is_ok());
    assert!(matches!(save(Counted { a: 1.0, b: 8.0 }), Err(Error::Other(_))));
    let now = block_on(load_space::<_, Counted>(&store, &crypto, &space, 0)).unwrap().unwrap();
    assert_eq!(now.document, Counted { a: 8.0, b: 1.0 });
}

#[test]
fn an_older_app_neither_opens_nor_overwrites_what_a_newer_one_saved() {
    let (store, crypto) = (MemoryStore::new(), TestCrypto::new());
    let (kdf, space) = setup(&crypto, COUNTED_ID, "x");
    let old = block_on(create_space(&store, &crypto, &space, &kdf, "N", COUNTED, "2026-01-01")).unwrap();
    let new = block_on(load_space::<_, NewerCounted>(&store, &crypto, &space, 0)).unwrap().unwrap();
    let edited = NewerCounted(Counted { a: 2.0, b: 1.0 });
    block_on(save_space(&store, &crypto, &space, &new, "N", edited, None, "2026-01-02")).unwrap();
    assert!(block_on(load_space::<_, Counted>(&store, &crypto, &space, 0)).is_err());
    let edited = Counted { a: 1.0, b: 2.0 };
    assert!(block_on(save_space(&store, &crypto, &space, &old, "N", edited, None, "2026-01-03")).is_err());
}

#[test]
fn a_copy_with_a_half_typed_field_still_opens() {
    use spaces_core::offline::{Pending, make_copy, open_copy};
    let (store, crypto) = (MemoryStore::new(), TestCrypto::new());
    let (kdf, space) = setup(&crypto, COUNTED_ID, "x");
    let synced = block_on(create_space(&store, &crypto, &space, &kdf, "N", COUNTED, "2026-01-01")).unwrap();
    let document = Counted { a: f64::NAN, b: 2.0 };
    let pending = Pending { document, name: "N".into(), edit: Default::default() };
    let copy = block_on(make_copy(&crypto, &space, &synced, Some(&pending))).unwrap();
    let (opened, draft) = block_on(open_copy::<_, Counted>(&crypto, &space, &copy, 0)).unwrap();
    assert_eq!((opened.document, draft), (COUNTED, None));
}

#[test]
fn edits_after_a_merged_save_without_an_answer_keep_what_others_changed() {
    let (crypto, store) = (TestCrypto::new(), MemoryStore::new());
    let (kdf, space) = setup(&crypto, ID, "geheim");
    let base = block_on(create_space(&store, &crypto, &space, &kdf, "N", Notes::of(&["a", "b"]), NOW)).unwrap();
    let other = base.document.clone().with("n1", "B");
    block_on(save_space(&store, &crypto, &space, &base, "N", other, None, NOW)).unwrap();
    let save = |text: &str, edited: &str, now: &str| {
        let document = base.document.clone().with("n0", text);
        block_on(save_space_with(&store, &crypto, &space, &base, "N", document, None, &stamp(edited), now))
            .unwrap()
            .synced
    };
    let merged = save("A", LATER, EVENING);
    assert_eq!(merged.document, Notes::of(&["A", "B"]));
    // The answer got lost: the same again changes nothing, a newer edit only its own note.
    assert_eq!(save("A", LATER, EVENING), merged);
    let next = "2026-12-14T08:00:00.000Z";
    assert_eq!(save("A2", next, next).document, Notes::of(&["A2", "B"]));
}
