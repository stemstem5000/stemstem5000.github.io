//! From the device's access to an open space: reads its file, then unlocks
//! it, repairs it or opens it. Spaces are created by their people (see
//! `start::create_card`).

use std::marker::PhantomData;
use std::rc::Rc;

use leptos::prelude::*;
use leptos::task::spawn_local;
use spaces_core::crypto::{DEFAULT_ITERATIONS, new_kdf_params};
use spaces_core::device::KnownSpace;
use spaces_core::offline::open_copy;
use spaces_core::space::{
    SpaceFile, create_space, deleted_on_purpose, find_restorable, open_space_file, parse_space_file, restore_space,
    space_path,
};
use spaces_core::{Crypto, DataStore, Error, KdfParams, Space, Synced};
use web_sys::CryptoKey;

use super::switcher::space_name;
use crate::account::{add_space, derive_space_key, holds_space, key_from_account};
use crate::browser::now_iso;
use crate::config::app;
use crate::device::{StoredKey, clear_key, load_access, load_key, load_seen_revision, store_key};
use crate::editor::{Doc, SpaceEditor};
use crate::offline::load_copy;
use crate::store::{Store, open_data_store};
use crate::web_crypto::WebCrypto;

pub const MIN_PASSPHRASE: usize = 10;

/// What is wrong with the space's file. Anyone with a token for the data
/// repository can delete or overwrite it; the history still holds the real versions.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Damage {
    /// The file is gone.
    Deleted,
    /// The file is not a file of this app.
    Invalid,
    /// The file does not open with the key this device remembers.
    Foreign,
    /// The file is older than a version this device has seen.
    Rollback,
    /// One of the space's people deleted it; bringing it back undoes that.
    DeletedOnPurpose,
}

impl Damage {
    fn text(self) -> String {
        let of = app().words.of_space;
        match self {
            Damage::Deleted => format!("Die Datei {of} wurde aus dem Repository gelöscht."),
            Damage::Invalid => format!("Die Datei {of} im Repository ist beschädigt."),
            Damage::Foreign => format!(
                "Die Datei {of} lässt sich mit dem auf diesem Gerät gespeicherten Schlüssel nicht mehr öffnen – sie wurde ersetzt."
            ),
            Damage::Rollback => format!(
                "Im Repository liegt eine ältere Version {of} als die, die dieses Gerät schon kannte – jemand hat sie zurückgesetzt."
            ),
            Damage::DeletedOnPurpose => format!("{} wurde gelöscht.", app().words.this_space),
        }
    }
}

enum Phase<D> {
    Loading,
    Error {
        message: String,
        access_problem: bool,
    },
    Setup(SpaceEntry),
    Unlock {
        entry: SpaceEntry,
        file: SpaceFile,
        sha: String,
    },
    Damaged {
        entry: SpaceEntry,
        damage: Damage,
        sha: Option<String>,
    },
    /// One of the space's people deleted it; `sha` if the marked version is still there.
    Gone {
        entry: SpaceEntry,
        sha: Option<String>,
    },
    Ready(Opened<D>),
}

impl<D: Clone> Clone for Phase<D> {
    fn clone(&self) -> Self {
        match self {
            Phase::Loading => Phase::Loading,
            Phase::Error { message, access_problem } => {
                Phase::Error { message: message.clone(), access_problem: *access_problem }
            }
            Phase::Setup(entry) => Phase::Setup(entry.clone()),
            Phase::Unlock { entry, file, sha } => {
                Phase::Unlock { entry: entry.clone(), file: file.clone(), sha: sha.clone() }
            }
            Phase::Damaged { entry, damage, sha } => {
                Phase::Damaged { entry: entry.clone(), damage: *damage, sha: sha.clone() }
            }
            Phase::Gone { entry, sha } => Phase::Gone { entry: entry.clone(), sha: sha.clone() },
            Phase::Ready(opened) => Phase::Ready(opened.clone()),
        }
    }
}

/// The space being opened: its id and its name as far as known.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SpaceEntry {
    pub id: String,
    pub label: String,
}

/// An unlocked space, ready to be edited.
pub struct Opened<D> {
    pub store: Rc<Store>,
    pub entry: SpaceEntry,
    pub space: Space<CryptoKey>,
    pub synced: Synced<D>,
    /// Opened from the copy on this device, because the repository could not be reached.
    pub offline: bool,
}

impl<D: Clone> Clone for Opened<D> {
    fn clone(&self) -> Self {
        Opened {
            store: self.store.clone(),
            entry: self.entry.clone(),
            space: self.space.clone(),
            synced: self.synced.clone(),
            offline: self.offline,
        }
    }
}

impl<D: Doc> Opened<D> {
    /// The editor of the opened space. A space from before names were kept in
    /// its file gets the name it had, saved with the next change; one whose
    /// file lacks the name in plain text is saved once right away.
    pub fn editor(&self) -> SpaceEditor<D> {
        let editor = SpaceEditor::new(self.store.clone(), self.space.clone(), self.synced.clone());
        if self.synced.name.is_empty() && !self.entry.label.is_empty() {
            editor.name.set(self.entry.label.clone());
        }
        editor.offline.set(self.offline);
        // Files from before the name was listed in plain text get it now, for the admin.
        if !self.offline && self.synced.needs_listed_name() {
            editor.save_now();
        }
        editor
    }
}

async fn resolve<D: Doc>(store: &Rc<Store>, known: &KnownSpace) -> Result<Phase<D>, Error> {
    let mut entry = SpaceEntry { id: known.id.clone(), label: known.label.clone() };
    let path = space_path(&entry.id);
    let remote = match store.read(&path).await {
        Err(Error::Offline) => return from_copy(store, entry).await,
        other => other?,
    };
    let Some(remote) = remote else {
        if !store.history(&path, 1).await?.is_empty() {
            // Deleted by one of its people, or by someone else? Only the key tells.
            if let Some(stored) = load_key(&entry.id).await {
                let space = Space { id: entry.id.clone(), key: stored.key };
                if deleted_on_purpose::<_, D>(&**store, &WebCrypto, &space).await? {
                    return Ok(Phase::Gone { entry, sha: None });
                }
            }
            return Ok(Phase::Damaged { entry, damage: Damage::Deleted, sha: None });
        }
        return Ok(Phase::Error {
            message: format!("{} gibt es nicht (mehr). Bitte um einen neuen Einladungslink.", app().words.this_space),
            access_problem: true,
        });
    };
    let file = match parse_space_file::<D>(&remote.text, &entry.id) {
        Ok(file) => file,
        Err(Error::InvalidSpaceFile(_)) => {
            return Ok(Phase::Damaged { entry, damage: Damage::Invalid, sha: Some(remote.sha) });
        }
        Err(error) => return Err(error),
    };
    // The name in plain text shows before the space is unlocked.
    if entry.label.is_empty()
        && let Some(name) = &file.name
    {
        entry.label = name.clone();
    }

    // The account holds the key (also for a device that never opened the space).
    let mut stored = load_key(&entry.id).await;
    if stored.as_ref().is_none_or(|s| s.salt != file.kdf.salt)
        && let Some(from_account) = key_from_account(&entry.id).await
    {
        stored = Some(from_account);
    }
    // Not in the account yet (spaces from before accounts): the passphrase once puts it there.
    if holds_space(&entry.id).await == Some(false) {
        return Ok(Phase::Unlock { entry, file, sha: remote.sha });
    }
    let Some(stored) = stored else { return Ok(Phase::Unlock { entry, file, sha: remote.sha }) };
    // This device opened the space before: the file must still open with the same key and must not be older.
    if stored.salt != file.kdf.salt {
        return Ok(Phase::Damaged { entry, damage: Damage::Foreign, sha: Some(remote.sha) });
    }
    let space = Space { id: entry.id.clone(), key: stored.key };
    let seen = load_seen_revision(&entry.id, &file.kdf.salt);
    match open_space_file(&WebCrypto, &space, &file, &remote.sha, seen).await {
        Ok(synced) => Ok(Phase::Ready(Opened { store: store.clone(), entry, space, synced, offline: false })),
        Err(Error::Decryption) => Ok(Phase::Damaged { entry, damage: Damage::Foreign, sha: Some(remote.sha) }),
        Err(Error::Rollback { .. }) => Ok(Phase::Damaged { entry, damage: Damage::Rollback, sha: Some(remote.sha) }),
        Err(Error::Deleted) => Ok(Phase::Gone { entry, sha: Some(remote.sha) }),
        Err(error) => Err(error),
    }
}

/// Without a connection: the space as this device last had it, if it opened it before.
async fn from_copy<D: Doc>(store: &Rc<Store>, entry: SpaceEntry) -> Result<Phase<D>, Error> {
    let (Some(stored), Some(copy)) = (load_key(&entry.id).await, load_copy(&entry.id).await) else {
        return Err(Error::Offline);
    };
    let space = Space { id: entry.id.clone(), key: stored.key };
    let seen = load_seen_revision(&entry.id, &stored.salt);
    // A copy that does not open (other key, older than seen) is no use; say there is no connection.
    let (synced, _) = open_copy::<_, D>(&WebCrypto, &space, &copy, seen).await.map_err(|_| Error::Offline)?;
    Ok(Phase::Ready(Opened { store: store.clone(), entry, space, synced, offline: true }))
}

/// Keeps the key on this device and, with its raw bytes, in the account.
/// Without IndexedDB the passphrase is asked each time on this device.
async fn remember(space_id: &str, kdf: &KdfParams, key: &CryptoKey, raw: &[u8], name: &str) {
    store_key(space_id, &kdf.salt, key).await;
    let _ = add_space(space_id, raw, &kdf.salt, name).await;
}

fn name_of<D>(entry: &SpaceEntry, synced: Option<&Synced<D>>) -> String {
    synced.map(|s| s.name.clone()).filter(|n| !n.is_empty()).unwrap_or_else(|| entry.label.clone())
}

/// Keys of a space are not Send, so the phase is a local signal.
struct Gate<D: Doc> {
    phase: RwSignal<Phase<D>, LocalStorage>,
    store: StoredValue<Rc<Store>, LocalStorage>,
}

impl<D: Doc> Clone for Gate<D> {
    fn clone(&self) -> Self {
        *self
    }
}

impl<D: Doc> Copy for Gate<D> {}

impl<D: Doc> Gate<D> {
    fn ready(self, entry: SpaceEntry, space: Space<CryptoKey>, synced: Synced<D>) {
        let store = self.store.get_value();
        self.phase.set(Phase::Ready(Opened { store, entry, space, synced, offline: false }));
    }
}

fn unlock_form<D: Doc>(gate: Gate<D>, entry: SpaceEntry, file: SpaceFile, sha: String) -> impl IntoView {
    let failed = RwSignal::new(false);
    let passphrase = RwSignal::new(String::new());
    let busy = RwSignal::new(false);
    let error = RwSignal::new(None::<String>);
    let title = format!("{} entsperren", space_name(&entry.label, &entry.id));
    let data = StoredValue::new((entry, file, sha));

    let submit = move |ev: leptos::ev::SubmitEvent| {
        ev.prevent_default();
        busy.set(true);
        error.set(None);
        let (entry, file, sha) = data.get_value();
        let phrase = passphrase.get_untracked();
        spawn_local(async move {
            let result = async {
                let (key, raw) = derive_space_key(&phrase, &file.kdf).await?;
                let space = Space { id: entry.id.clone(), key: key.clone() };
                let seen = load_seen_revision(&entry.id, &file.kdf.salt);
                match open_space_file::<_, D>(&WebCrypto, &space, &file, &sha, seen).await {
                    Ok(synced) => {
                        remember(&entry.id, &file.kdf, &key, &raw, &name_of(&entry, Some(&synced))).await;
                        gate.ready(entry.clone(), space, synced);
                        Ok(())
                    }
                    Err(Error::Rollback { .. }) => {
                        // The passphrase is right; the repair needs the key.
                        remember(&entry.id, &file.kdf, &key, &raw, &name_of::<D>(&entry, None)).await;
                        gate.phase.set(Phase::Damaged {
                            entry: entry.clone(),
                            damage: Damage::Rollback,
                            sha: Some(sha.clone()),
                        });
                        Ok(())
                    }
                    Err(Error::Deleted) => {
                        remember(&entry.id, &file.kdf, &key, &raw, &name_of::<D>(&entry, None)).await;
                        gate.phase.set(Phase::Gone { entry: entry.clone(), sha: Some(sha.clone()) });
                        Ok(())
                    }
                    Err(e) => Err(e),
                }
            }
            .await;
            match result {
                Err(Error::Decryption) => {
                    failed.try_set(true);
                    error.try_set(Some("Die Passphrase stimmt nicht.".into()));
                }
                Err(e) => {
                    error.try_set(Some(e.to_string()));
                }
                Ok(()) => {}
            }
            busy.try_set(false);
        });
    };
    let repair = move |_| {
        let (entry, _, sha) = data.get_value();
        gate.phase.set(Phase::Damaged { entry, damage: Damage::Foreign, sha: Some(sha) });
    };

    view! {
        <form class="card start-card" on:submit=submit>
            <h2>{title}</h2>
            <p class="muted">
                "Gib die Passphrase " {app().words.of_space} " einmal ein. Danach liegt der Schlüssel in deinem Konto, "
                "und alle deine Geräte öffnen es ohne Passphrase."
            </p>
            <label class="field">
                <span class="field__label">"Passphrase"</span>
                <input type="password" autocomplete="current-password" autofocus
                    prop:value=move || passphrase.get() on:input=move |ev| passphrase.set(event_target_value(&ev)) />
            </label>
            <button type="submit" class="button button--primary" disabled=move || busy.get() || passphrase.with(String::is_empty)>
                {move || if busy.get() { "Prüfe …" } else { "Entsperren" }}
            </button>
            {move || error.get().map(|e| view! { <p class="banner banner--error" role="alert">{e}</p> })}
            <Show when=move || failed.get()>
                <p class="muted">
                    "Sicher, dass die Passphrase stimmt? Dann wurde die Datei vielleicht ersetzt. "
                    <button type="button" class="link-button" on:click=repair>"Aus dem Verlauf wiederherstellen"</button>
                </p>
            </Show>
        </form>
    }
}

/// How a new space starts: the app's choice (e.g. «Mit Beispielgerichten starten») or always empty.
pub struct Starter<D> {
    /// Label of a checkbox, checked at first; None for no choice.
    pub option: Option<&'static str>,
    /// The first document, given whether the option is checked.
    pub document: fn(bool) -> D,
}

impl<D> Clone for Starter<D> {
    fn clone(&self) -> Self {
        *self
    }
}

impl<D> Copy for Starter<D> {}

fn setup_form<D: Doc>(
    gate: Gate<D>,
    entry: SpaceEntry,
    starter: Starter<D>,
    on_exists: impl Fn() + Copy + 'static,
) -> impl IntoView {
    let passphrase = RwSignal::new(String::new());
    let repeat = RwSignal::new(String::new());
    let option = RwSignal::new(true);
    let busy = RwSignal::new(false);
    let error = RwSignal::new(None::<String>);
    let too_short = move || passphrase.with(|p| p.chars().count() < MIN_PASSPHRASE);
    let mismatch = move || repeat.with(|r| !r.is_empty() && *r != passphrase.get());
    let title = format!("{} einrichten", space_name(&entry.label, &entry.id));
    let entry = StoredValue::new(entry);
    let words = app().words;

    let submit = move |ev: leptos::ev::SubmitEvent| {
        ev.prevent_default();
        if too_short() || passphrase.get_untracked() != repeat.get_untracked() {
            return;
        }
        busy.set(true);
        error.set(None);
        let entry = entry.get_value();
        let (phrase, with_option) = (passphrase.get_untracked(), option.get_untracked());
        let store = gate.store.get_value();
        spawn_local(async move {
            let result = async {
                let kdf = new_kdf_params(&WebCrypto, DEFAULT_ITERATIONS);
                let (key, raw) = derive_space_key(&phrase, &kdf).await?;
                let space = Space { id: entry.id.clone(), key: key.clone() };
                let document = (starter.document)(starter.option.is_some() && with_option);
                let synced =
                    create_space(&*store, &WebCrypto, &space, &kdf, &entry.label, document, &now_iso()).await?;
                remember(&entry.id, &kdf, &key, &raw, &name_of(&entry, Some(&synced))).await;
                gate.ready(entry.clone(), space, synced);
                Ok::<_, Error>(())
            }
            .await;
            match result {
                Err(Error::Conflict) => on_exists(), // someone else set it up meanwhile: unlock instead
                Err(e) => {
                    error.try_set(Some(e.to_string()));
                }
                Ok(()) => {}
            }
            busy.try_set(false);
        });
    };

    view! {
        <form class="card start-card setup" on:submit=submit>
            <h2>{title}</h2>
            <p class="muted">
                "Wähle eine Passphrase. Damit verschlüsselt die App " {words.content} " vor dem Speichern – "
                "ohne Passphrase kann niemand die Daten lesen, auch nicht der Admin. Wer sie vergisst, kommt nicht mehr an die Daten: "
                "Lege sie in einem Passwortmanager ab und gib sie allen, die du einlädst."
            </p>
            <label class="field" class:field--invalid=move || !passphrase.with(String::is_empty) && too_short()>
                <span class="field__label">"Passphrase (mindestens " {MIN_PASSPHRASE} " Zeichen, z. B. vier Wörter)"</span>
                <input type="password" autocomplete="new-password" autofocus
                    prop:value=move || passphrase.get() on:input=move |ev| passphrase.set(event_target_value(&ev)) />
            </label>
            <label class="field" class:field--invalid=mismatch>
                <span class="field__label">"Passphrase wiederholen"</span>
                <input type="password" autocomplete="new-password"
                    prop:value=move || repeat.get() on:input=move |ev| repeat.set(event_target_value(&ev)) />
                <Show when=mismatch><span class="field__error">"Stimmt nicht überein"</span></Show>
            </label>
            {starter.option.map(|label| view! {
                <label class="checkbox">
                    <input type="checkbox" prop:checked=move || option.get() on:change=move |ev| option.set(event_target_checked(&ev)) />
                    {label}
                </label>
            })}
            <button type="submit" class="button button--primary"
                disabled=move || busy.get() || too_short() || passphrase.get() != repeat.get()>
                {move || if busy.get() { "Richte ein …".to_owned() } else { format!("{} einrichten", words.space) }}
            </button>
            {move || error.get().map(|e| view! { <p class="banner banner--error" role="alert">{e}</p> })}
        </form>
    }
}

/// Brings back the newest genuine version from the repository's history.
fn repair_form<D: Doc>(
    gate: Gate<D>,
    entry: SpaceEntry,
    damage: Damage,
    sha: Option<String>,
    on_retry: impl Fn() + Copy + 'static,
    on_unlock_instead: impl Fn() + Copy + 'static,
    on_leave: Callback<()>,
) -> impl IntoView {
    // None while loading; Some(None) if this device has no key.
    let stored = RwSignal::new_local(None::<Option<StoredKey>>);
    let passphrase = RwSignal::new(String::new());
    let busy = RwSignal::new(false);
    let error = RwSignal::new(None::<String>);
    let nothing_found = RwSignal::new(false);
    let title = format!("{}: Daten wiederherstellen", space_name(&entry.label, &entry.id));
    let data = StoredValue::new((entry, sha));
    let words = app().words;
    {
        let id = data.with_value(|(e, _)| e.id.clone());
        spawn_local(async move {
            let key = load_key(&id).await;
            stored.try_set(Some(key));
        });
    }
    let loaded = move || stored.with(Option::is_some);
    let needs_passphrase = move || stored.with(|s| matches!(s, Some(None)));

    let restore = move |ev: leptos::ev::SubmitEvent| {
        ev.prevent_default();
        busy.set(true);
        error.set(None);
        nothing_found.set(false);
        let (entry, sha) = data.get_value();
        let device_key = stored.get_untracked().flatten();
        let phrase = passphrase.get_untracked();
        let store = gate.store.get_value();
        spawn_local(async move {
            let key_for = |kdf: KdfParams| {
                let device_key = device_key.clone();
                let phrase = phrase.clone();
                async move {
                    if let Some(stored) = device_key.filter(|s| s.salt == kdf.salt) {
                        return Ok(Some(stored.key));
                    }
                    if phrase.is_empty() { Ok(None) } else { WebCrypto.derive_key(&phrase, &kdf).await.map(Some) }
                }
            };
            let result = async {
                let Some(found) = find_restorable::<_, D, _, _>(&*store, &WebCrypto, &entry.id, key_for).await? else {
                    nothing_found.try_set(true);
                    return Ok(());
                };
                let synced = restore_space::<_, D>(&*store, &WebCrypto, &found, sha.as_deref()).await?;
                store_key(&entry.id, &found.kdf.salt, &found.space.key).await;
                // A key from the passphrase (not the device's) goes into the account too.
                if !phrase.is_empty()
                    && let Ok((_, raw)) = derive_space_key(&phrase, &found.kdf).await
                {
                    let _ = add_space(&entry.id, &raw, &found.kdf.salt, &name_of(&entry, Some(&synced))).await;
                }
                gate.ready(entry.clone(), found.space, synced);
                Ok::<_, Error>(())
            }
            .await;
            match result {
                Err(Error::Conflict) => on_retry(), // changed meanwhile: look again
                Err(e) => {
                    error.try_set(Some(e.to_string()));
                }
                Ok(()) => {}
            }
            busy.try_set(false);
        });
    };
    let setup_instead = move |_| gate.phase.set(Phase::Setup(data.with_value(|(e, _)| e.clone())));

    view! {
        <form class="card start-card stack" on:submit=restore>
            <h2>{title}</h2>
            <p class="banner banner--error" role="alert">{damage.text()}</p>
            {if damage == Damage::DeletedOnPurpose {
                view! {
                    <p class="muted">
                        "Jede gespeicherte Version ist im Verlauf erhalten: Die App holt die letzte vor dem Löschen zurück, "
                        "für alle, die dabei waren."
                    </p>
                }.into_any()
            } else {
                view! {
                    <p class="muted">
                        "Jemand mit Zugang zum Daten-Repository hat das getan – lesen konnte er die Daten nicht. Jede gespeicherte "
                        "Version ist im Verlauf erhalten: Die App sucht die neuste, die sich mit eurem Schlüssel öffnen lässt, und "
                        "macht sie wieder zur aktuellen. Sag dem Admin Bescheid."
                    </p>
                }.into_any()
            }}
            <Show when=needs_passphrase>
                <label class="field">
                    <span class="field__label">"Passphrase " {words.of_space}</span>
                    <input type="password" autocomplete="current-password" autofocus
                        prop:value=move || passphrase.get() on:input=move |ev| passphrase.set(event_target_value(&ev)) />
                </label>
            </Show>
            <div class="button-row">
                <button type="submit" class="button button--primary"
                    disabled=move || busy.get() || !loaded() || (needs_passphrase() && passphrase.with(String::is_empty))>
                    {move || if busy.get() {
                        "Suche im Verlauf …"
                    } else if damage == Damage::DeletedOnPurpose {
                        "Wiederherstellen"
                    } else {
                        "Neuste gültige Version wiederherstellen"
                    }}
                </button>
                {(damage == Damage::Foreign).then(|| view! {
                    <button type="button" class="button button--ghost" on:click=move |_| on_unlock_instead()>
                        "Mit Passphrase entsperren"
                    </button>
                })}
            </div>
            {matches!(damage, Damage::Deleted | Damage::DeletedOnPurpose).then(|| view! {
                <p class="muted">
                    "Absichtlich gelöscht? Dann entferne den Eintrag von diesem Gerät. "
                    <button type="button" class="link-button" on:click=move |_| on_leave.run(())>"Von diesem Gerät entfernen"</button>
                </p>
            })}
            <Show when=move || nothing_found.get()>
                <div class="banner banner--error" role="alert">
                    <p>
                        "Im Verlauf ist keine Version, die sich "
                        {move || if needs_passphrase() { "mit dieser Passphrase" } else { "mit dem Schlüssel dieses Geräts" }}
                        " öffnen lässt."
                    </p>
                    {(damage == Damage::Deleted).then(|| view! {
                        <button type="button" class="button" on:click=setup_instead>{format!("{} neu einrichten", words.space)}</button>
                    })}
                </div>
            </Show>
            {move || error.get().map(|e| view! { <p class="banner banner--error" role="alert">{e}</p> })}
        </form>
    }
}

/// A space one of its people deleted: remove it from this device, or bring it back.
fn gone_card<D: Doc>(gate: Gate<D>, entry: SpaceEntry, sha: Option<String>, on_leave: Callback<()>) -> impl IntoView {
    let words = app().words;
    let title = format!("«{}» wurde gelöscht", space_name(&entry.label, &entry.id));
    let data = StoredValue::new((entry, sha));
    let undo = move |_| {
        let (entry, sha) = data.get_value();
        gate.phase.set(Phase::Damaged { entry, damage: Damage::DeletedOnPurpose, sha });
    };
    view! {
        <section class="card start-card stack">
            <h2>{title}</h2>
            <p class="muted">
                "Jemand, der dabei war, hat " {words.content} " für alle gelöscht. Entferne den Eintrag von diesem Gerät. "
                "War das ein Versehen, lässt sich die letzte Version zurückholen."
            </p>
            <div class="button-row">
                <button type="button" class="button button--primary" on:click=move |_| on_leave.run(())>
                    "Von diesem Gerät entfernen"
                </button>
                <button type="button" class="button button--ghost" on:click=undo>"Wiederherstellen …"</button>
            </div>
        </section>
    }
}

/// Opens the space `known`: checks it, then asks for what is missing, and
/// shows `workspace` once it is open. Build it anew (e.g. keyed by the
/// space's id) to open another space.
pub fn space_gate<D: Doc, V: IntoView + 'static>(
    known: KnownSpace,
    starter: Starter<D>,
    // The name of the space, once known (for the device's list).
    on_label: impl Fn(String) + 'static,
    // Log out of this space on this device.
    on_leave: Callback<()>,
    // Header shown while the space is not open yet.
    header: impl Fn() -> AnyView + Send + Sync + 'static,
    workspace: impl Fn(Opened<D>) -> V + Send + Sync + 'static,
) -> impl IntoView {
    let gate: Gate<D> = Gate {
        phase: RwSignal::new_local(Phase::Loading),
        // The device's current access, so a new access link revives every space; else the invitation's token.
        store: StoredValue::new_local(open_data_store(&load_access().unwrap_or_else(|| known.token.clone()))),
    };
    let known = StoredValue::new(known);
    let check = move || {
        gate.phase.set(Phase::Loading);
        let store = gate.store.get_value();
        let known = known.get_value();
        spawn_local(async move {
            let phase = resolve::<D>(&store, &known).await.unwrap_or_else(|error| Phase::Error {
                access_problem: matches!(error, Error::Access),
                message: if error == Error::Offline {
                    format!(
                        "Keine Verbindung. {} ist auf diesem Gerät noch nicht für unterwegs gesichert: Öffne ihn einmal mit Verbindung, dann geht es auch ohne.",
                        app().words.this_space
                    )
                } else {
                    error.to_string()
                },
            });
            gate.phase.try_set(phase);
        });
    };
    check();

    // Remember the name for the switcher.
    let on_label = StoredValue::new_local(on_label);
    Effect::new(move |_| {
        let label = gate.phase.with(|p| match p {
            Phase::Setup(entry)
            | Phase::Unlock { entry, .. }
            | Phase::Damaged { entry, .. }
            | Phase::Gone { entry, .. } => Some(entry.label.clone()),
            Phase::Ready(Opened { entry, synced, .. }) => {
                Some(if synced.name.is_empty() { entry.label.clone() } else { synced.name.clone() })
            }
            _ => None,
        });
        if let Some(label) = label.filter(|l| !l.is_empty()) {
            on_label.with_value(|f| f(label));
        }
    });

    let content = move || {
        match gate.phase.get() {
        Phase::Loading => view! { <p class="muted">"Lade …"</p> }.into_any(),
        Phase::Error { message, access_problem } => view! {
            <section class="card start-card">
                <h2>"Das hat nicht geklappt"</h2>
                <p class="banner banner--error" role="alert">{message}</p>
                <div class="button-row">
                    <button type="button" class="button button--primary" on:click=move |_| check()>"Erneut versuchen"</button>
                    <button type="button" class="button button--ghost" on:click=move |_| on_leave.run(())>
                        {if access_problem { "Von diesem Gerät entfernen" } else { "Zurück" }}
                    </button>
                </div>
            </section>
        }
        .into_any(),
        Phase::Setup(entry) => setup_form(gate, entry, starter, check).into_any(),
        Phase::Unlock { entry, file, sha } => unlock_form(gate, entry, file, sha).into_any(),
        Phase::Damaged { entry, damage, sha } => {
            let id = entry.id.clone();
            let unlock_instead = move || {
                // The file was replaced but the user knows its passphrase: forget this device's key and ask for it.
                let id = id.clone();
                spawn_local(async move {
                    clear_key(&id).await;
                    check();
                });
            };
            let unlock_instead = StoredValue::new(unlock_instead);
            repair_form(gate, entry, damage, sha, check, move || unlock_instead.with_value(|f| f()), on_leave)
                .into_any()
        }
        Phase::Gone { entry, sha } => gone_card(gate, entry, sha, on_leave).into_any(),
        Phase::Ready(_) => ().into_any(),
    }
    };

    // The workspace is only built once per opened space, not on every phase change.
    let ready = Memo::new(move |_| gate.phase.with(|p| matches!(p, Phase::Ready(_))));
    let _marker: PhantomData<D> = PhantomData;
    move || {
        if ready.get() {
            let Phase::Ready(opened) = gate.phase.get_untracked() else { return ().into_any() };
            workspace(opened).into_any()
        } else {
            view! {
                <main class="app app--narrow">
                    {header()}
                    {content}
                </main>
            }
            .into_any()
        }
    }
}
