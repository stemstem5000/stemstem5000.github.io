//! From the device's access to an open space: reads its file, then unlocks
//! it, repairs it or opens it. Spaces are created by their people (see
//! `start::create_card`).

use spaces_core::lang::tr;
use spaces_core::trf;
use std::marker::PhantomData;
use std::rc::Rc;

use leptos::prelude::*;
use leptos::task::spawn_local;
use spaces_core::crypto::{new_random_key, random_key_params};
use spaces_core::device::KnownSpace;
use spaces_core::offline::{open_copy, reapply};
use spaces_core::space::{
    SpaceFile, create_space_with, deleted_on_purpose, find_restorable, open_space_file, parse_space_file, rekeyed_by,
    restore_space, space_path,
};
use spaces_core::{Crypto, DataStore, Error, KdfParams, Space, Synced};
use web_sys::CryptoKey;

use super::invitations::{ask_for_invitation, own_waiting_cards};
use super::switcher::space_name;
use crate::account::{add_space, derive_space_key, holds_space, key_from_account, reload};
use crate::browser::now_iso;
use crate::config::app;
use crate::device::{StoredKey, clear_key, load_access, load_key, load_last_seen, load_seen_revision, store_key};
use crate::editor::{Doc, SpaceEditor};
use crate::invites::{last_members, own_member, renewed_key};
use crate::offline::load_copy;
use crate::state::Spaces;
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
    /// The file has a new key: someone in the space renewed it (as its history says).
    Rekeyed,
}

impl Damage {
    fn text(self) -> String {
        let of = app().words().of_space;
        match self {
            Damage::Deleted => trf!(
                "Die Datei {of} wurde aus dem Repository gelöscht.",
                "The file {of} was deleted from the repository."
            ),
            Damage::Invalid => {
                trf!("Die Datei {of} im Repository ist beschädigt.", "The file {of} in the repository is damaged.")
            }
            Damage::Foreign => trf!(
                "Die Datei {of} lässt sich mit deinem Schlüssel nicht mehr öffnen. Entweder hat jemand, der dabei ist, \
                 den Schlüssel erneuert – dann brauchst du eine neue Einladung –, oder die Datei wurde ersetzt.",
                "The file {of} can no longer be opened with your key. Either a member has renewed the key – then you need a new invitation – or the file was replaced."
            ),
            Damage::Rollback => trf!(
                "Im Repository liegt eine ältere Version {of} als die, die dieses Gerät schon kannte – jemand hat sie zurückgesetzt.",
                "The repository holds an older version {of} than the one this device already knew – someone has reset it."
            ),
            Damage::DeletedOnPurpose => trf!("{} wurde gelöscht.", "{} was deleted.", app().words().this_space),
            Damage::Rekeyed => trf!("{} hat einen neuen Schlüssel.", "{} has a new key.", app().words().this_space),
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
    /// Opened from the copy on this device at once, while the repository is checked.
    pub from_copy: bool,
}

impl<D: Clone> Clone for Opened<D> {
    fn clone(&self) -> Self {
        Opened {
            store: self.store.clone(),
            entry: self.entry.clone(),
            space: self.space.clone(),
            synced: self.synced.clone(),
            offline: self.offline,
            from_copy: self.from_copy,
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
        // Files from before the name was listed in plain text get it now, for the admin;
        // and the space's list of members gets whoever opens it.
        editor.start(self.from_copy, self.offline);
        editor
    }
}

/// `unlock`: the person chose to open the space with an invitation or the
/// passphrase instead of the key they have (e.g. after the key was renewed).
async fn resolve<D: Doc>(store: &Rc<Store>, known: &KnownSpace, unlock: bool) -> Result<Phase<D>, Error> {
    let mut entry = SpaceEntry { id: known.id.clone(), label: known.label.clone() };
    let path = space_path(&entry.id);
    // Before reading: the editor of the copy may save meanwhile, and what was read then
    // is older than that without anyone having reset it.
    let last_seen = load_last_seen(app(), &entry.id);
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
            message: trf!(
                "{} gibt es nicht (mehr). Bitte darum, neu eingeladen zu werden.",
                "{} does not exist (any more). Ask to be invited again.",
                app().words().this_space
            ),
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
    let held = holds_space(&entry.id).await;
    // Not in the account yet: an invitation or (older spaces) the passphrase once puts it there.
    if unlock || held == Some(false) {
        return Ok(Phase::Unlock { entry, file, sha: remote.sha });
    }
    let Some(mut stored) = stored else { return Ok(Phase::Unlock { entry, file, sha: remote.sha }) };
    // Someone in the space gave it a new key: this person got it, too, unless they were taken out.
    if stored.salt != file.kdf.salt {
        let members = last_members::<D>(&entry.id, &stored).await;
        let mut renewed = renewed_key(&entry.id, &file.kdf.salt, &members).await?;
        if renewed.is_none() {
            // The open editor or another device may have been faster.
            reload().await?;
            renewed = key_from_account(&entry.id).await.filter(|k| k.salt == file.kdf.salt);
        }
        stored = renewed.unwrap_or(stored);
    }
    // This device opened the space before: the file must still open with the same key and must not be older.
    if stored.salt != file.kdf.salt {
        // A new key made by one of its people, most likely; else the file was replaced.
        let damage = if rekeyed_by(&**store, &entry.id).await?.is_some() { Damage::Rekeyed } else { Damage::Foreign };
        return Ok(Phase::Damaged { entry, damage, sha: Some(remote.sha) });
    }
    let space = Space { id: entry.id.clone(), key: stored.key };
    let seen = last_seen.filter(|(salt, _)| *salt == file.kdf.salt).map_or(0, |(_, revision)| revision);
    match open_space_file(&WebCrypto, &space, &file, &remote.sha, seen).await {
        Ok(synced) => {
            Ok(Phase::Ready(Opened { store: store.clone(), entry, space, synced, offline: false, from_copy: false }))
        }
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
    Ok(Phase::Ready(Opened { store: store.clone(), entry, space, synced, offline: true, from_copy: false }))
}

/// What is in a space right now, for a copy of it: the state in the
/// repository plus this device's edits that were not sent yet.
pub async fn read_document<D: Doc>(known: &KnownSpace) -> Result<D, Error> {
    let store = open_data_store(&load_access().ok_or(Error::Access)?);
    let name = space_name(&known.label, &known.id);
    let opened = match resolve::<D>(&store, known, false).await? {
        Phase::Ready(opened) => opened,
        Phase::Error { message, .. } => return Err(Error::Other(message)),
        _ => {
            return Err(Error::Other(trf!(
                "«{name}» lässt sich nicht kopieren. Öffne es zuerst: Dort steht, was fehlt.",
                "“{name}” cannot be copied. Open it first: it will tell you what is missing."
            )));
        }
    };
    let mut document = opened.synced.document.clone();
    if let Some(copy) = load_copy(&known.id).await
        && let Ok((base, Some(pending))) = open_copy::<_, D>(&WebCrypto, &opened.space, &copy, 0).await
    {
        document = reapply(&*store, &WebCrypto, &opened.space, &base, pending, &opened.synced).await?.document;
    }
    document.check().map_err(|_| {
        Error::Other(trf!(
            "In «{name}» sind Eingaben ungültig. Korrigiere sie zuerst.",
            "There is invalid input in “{name}”. Correct it first."
        ))
    })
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
    /// The next check asks for an invitation or the passphrase (see [`resolve`]).
    unlock: StoredValue<bool>,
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
        self.phase.set(Phase::Ready(Opened { store, entry, space, synced, offline: false, from_copy: false }));
    }
}

/// The invitations that wait, inside the gate: the one to this space opens it.
fn waiting_here(on_retry: impl Fn() + Copy + Send + Sync + 'static) -> impl IntoView {
    use_context::<Spaces>().map(|spaces| {
        spaces.look_for_invitations();
        own_waiting_cards(spaces, true, Callback::new(move |_| on_retry()))
    })
}

/// A space with a random key opens only with an invitation.
fn needs_invite_card<D: Doc>(
    gate: Gate<D>,
    entry: SpaceEntry,
    sha: String,
    on_retry: impl Fn() + Copy + Send + Sync + 'static,
) -> impl IntoView {
    let words = app().words();
    let title = trf!("{} öffnen", "Open {}", space_name(&entry.label, &entry.id));
    let data = StoredValue::new((entry, sha));
    let repair = move |_| {
        let (entry, sha) = data.get_value();
        gate.phase.set(Phase::Damaged { entry, damage: Damage::Foreign, sha: Some(sha) });
    };
    view! {
        {waiting_here(on_retry)}
        <section class="card start-card stack">
            <h2>{title}</h2>
            <p class="muted">
                {words.this_space} {tr(" hat keine Passphrase, und dein Konto hat den Schlüssel nicht.", " has no passphrase, and your account does not have the key.")}
            </p>
            {ask_for_invitation()}
            <p class="muted">
                {tr("Sollte es eigentlich gehen? Dann wurde die Datei vielleicht ersetzt. ", "Should it actually work? Then the file may have been replaced. ")}
                <button type="button" class="link-button" on:click=repair>{tr("Aus dem Verlauf wiederherstellen", "Restore from the history")}</button>
            </p>
        </section>
    }
}

fn unlock_form<D: Doc>(
    gate: Gate<D>,
    entry: SpaceEntry,
    file: SpaceFile,
    sha: String,
    on_retry: impl Fn() + Copy + Send + Sync + 'static,
) -> impl IntoView {
    if file.kdf.random {
        return needs_invite_card(gate, entry, sha, on_retry).into_any();
    }
    let failed = RwSignal::new(false);
    let passphrase = RwSignal::new(String::new());
    let busy = RwSignal::new(false);
    let error = RwSignal::new(None::<String>);
    let title = trf!("{} entsperren", "Unlock {}", space_name(&entry.label, &entry.id));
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
                    error.try_set(Some(tr("Die Passphrase stimmt nicht.", "Wrong passphrase.").into()));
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
        {waiting_here(on_retry)}
        <form class="card start-card" on:submit=submit>
            <h2>{title}</h2>
            <p class="muted">
                {tr("Gib die Passphrase ", "Enter the passphrase ")} {app().words().of_space} {tr(" einmal ein, oder lass dich von jemandem, der dabei ist, ", " once, or ask a member to ")}
                {tr("neu einladen. Danach liegt der Schlüssel in deinem Konto, und alle deine Geräte öffnen es ohne Passphrase.", "invite you again. After that the key is in your account, and all your devices open it without a passphrase.")}
            </p>
            <label class="field">
                <span class="field__label">{tr("Passphrase", "Passphrase")}</span>
                <input type="password" autocomplete="current-password" autofocus
                    prop:value=move || passphrase.get() on:input=move |ev| passphrase.set(event_target_value(&ev)) />
            </label>
            <button type="submit" class="button button--primary" disabled=move || busy.get() || passphrase.with(String::is_empty)>
                {move || if busy.get() { tr("Prüfe …", "Checking …") } else { tr("Entsperren", "Unlock") }}
            </button>
            {move || error.get().map(|e| view! { <p class="banner banner--error" role="alert">{e}</p> })}
            <Show when=move || failed.get()>
                <p class="muted">
                    {tr("Sicher, dass die Passphrase stimmt? Dann wurde die Datei vielleicht ersetzt. ", "Sure that the passphrase is correct? Then the file may have been replaced. ")}
                    <button type="button" class="link-button" on:click=repair>{tr("Aus dem Verlauf wiederherstellen", "Restore from the history")}</button>
                </p>
            </Show>
        </form>
    }
    .into_any()
}

/// How a new space starts: the app's choice (e.g. «Mit Beispielgerichten starten») or always empty.
pub struct Starter<D> {
    /// Label of a checkbox, checked at first; None for no choice.
    pub option: Option<&'static str>,
    /// The first document, given whether the option is checked.
    pub document: fn(bool) -> D,
    /// A name to start with, from the username and today (`YYYY-MM-DD`); not
    /// used if the person has a space of that name already.
    pub suggest: Option<fn(&str, &str) -> String>,
    /// Whether the start page offers to copy a space the person has. For apps
    /// where a second one makes sense: a variant, next year's budget.
    pub copy: bool,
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
    let option = RwSignal::new(true);
    let busy = RwSignal::new(false);
    let error = RwSignal::new(None::<String>);
    let title = trf!("{} einrichten", "Set up {}", space_name(&entry.label, &entry.id));
    let entry = StoredValue::new(entry);
    let words = app().words();

    let submit = move |ev: leptos::ev::SubmitEvent| {
        ev.prevent_default();
        busy.set(true);
        error.set(None);
        let entry = entry.get_value();
        let with_option = option.get_untracked();
        let store = gate.store.get_value();
        spawn_local(async move {
            let result = async {
                let kdf = random_key_params(&WebCrypto);
                let (raw, key) = new_random_key(&WebCrypto).await?;
                let space = Space { id: entry.id.clone(), key: key.clone() };
                let document = (starter.document)(starter.option.is_some() && with_option);
                let members = own_member().await.into_iter().collect();
                let synced =
                    create_space_with(&*store, &WebCrypto, &space, &kdf, &entry.label, document, members, &now_iso())
                        .await?;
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
                {tr("Die App erzeugt einen neuen Schlüssel und verschlüsselt ", "The app creates a new key and encrypts ")} {words.content} {tr(" damit vor dem Speichern. ", " with it before saving. ")}
                {tr("Er liegt in deinem Konto; niemand sonst kann die Daten lesen, auch nicht der Admin. ", "The key is in your account; nobody else can read the data, not even the admin. ")}
                {tr("Andere lädst du danach in den Einstellungen ein.", "You can invite others in the settings afterwards.")}
            </p>
            {starter.option.map(|label| view! {
                <label class="checkbox">
                    <input type="checkbox" prop:checked=move || option.get() on:change=move |ev| option.set(event_target_checked(&ev)) />
                    {label}
                </label>
            })}
            <button type="submit" class="button button--primary" disabled=move || busy.get()>
                {move || if busy.get() { tr("Richte ein …", "Setting up …").to_owned() } else { trf!("{} einrichten", "Set up {}", words.space) }}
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
    on_retry: impl Fn() + Copy + Send + Sync + 'static,
    on_unlock_instead: impl Fn() + Copy + 'static,
    on_leave: Callback<()>,
) -> impl IntoView {
    // None while loading; Some(None) if this device has no key.
    let stored = RwSignal::new_local(None::<Option<StoredKey>>);
    let passphrase = RwSignal::new(String::new());
    let busy = RwSignal::new(false);
    let error = RwSignal::new(None::<String>);
    let nothing_found = RwSignal::new(false);
    let title = trf!("{}: Daten wiederherstellen", "{}: restore data", space_name(&entry.label, &entry.id));
    let data = StoredValue::new((entry, sha));
    let words = app().words();
    {
        let id = data.with_value(|(e, _)| e.id.clone());
        spawn_local(async move {
            let key = match load_key(&id).await {
                Some(key) => Some(key),
                None => key_from_account(&id).await,
            };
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
                        {tr("Jede gespeicherte Version ist im Verlauf erhalten: Die App holt die letzte vor dem Löschen zurück, ", "Every saved version is kept in the history: the app brings back the last one before it was deleted, ")}
                        {tr("für alle, die dabei waren.", "for everyone who was a member.")}
                    </p>
                }.into_any()
            } else {
                view! {
                    <p class="muted">
                        {tr("Jemand mit Zugang zum Daten-Repository hat das getan – lesen konnte er die Daten nicht. Jede gespeicherte ", "Someone with access to the data repository did this – they could not read the data. Every saved ")}
                        {tr("Version ist im Verlauf erhalten: Die App sucht die neuste, die sich mit eurem Schlüssel öffnen lässt, und ", "version is kept in the history: the app looks for the newest one that your key opens and ")}
                        {tr("macht sie wieder zur aktuellen. Sag dem Admin Bescheid.", "makes it the current one again. Tell the admin.")}
                    </p>
                }.into_any()
            }}
            <Show when=needs_passphrase>
                <label class="field">
                    <span class="field__label">{tr("Passphrase ", "Passphrase ")} {words.of_space}</span>
                    <input type="password" autocomplete="current-password" autofocus
                        prop:value=move || passphrase.get() on:input=move |ev| passphrase.set(event_target_value(&ev)) />
                </label>
            </Show>
            <div class="button-row">
                <button type="submit" class="button button--primary"
                    disabled=move || busy.get() || !loaded() || (needs_passphrase() && passphrase.with(String::is_empty))>
                    {move || if busy.get() {
                        tr("Suche im Verlauf …", "Searching the history …")
                    } else if damage == Damage::DeletedOnPurpose {
                        tr("Wiederherstellen", "Restore")
                    } else {
                        tr("Neuste gültige Version wiederherstellen", "Restore the newest valid version")
                    }}
                </button>
                {(damage == Damage::Foreign).then(|| view! {
                    <button type="button" class="button button--ghost" on:click=move |_| on_unlock_instead()>
                        {tr("Mit Einladung oder Passphrase öffnen", "Open with an invitation or passphrase")}
                    </button>
                })}
            </div>
            {matches!(damage, Damage::Deleted | Damage::DeletedOnPurpose).then(|| view! {
                <p class="muted">
                    {tr("Absichtlich gelöscht? Dann entferne den Eintrag von diesem Gerät. ", "Deleted on purpose? Then remove the entry from this device. ")}
                    <button type="button" class="link-button" on:click=move |_| on_leave.run(())>{tr("Von diesem Gerät entfernen", "Remove from this device")}</button>
                </p>
            })}
            <Show when=move || nothing_found.get()>
                <div class="banner banner--error" role="alert">
                    <p>
                        {tr("Im Verlauf ist keine Version, die sich ", "The history has no version that can be opened ")}
                        {move || if needs_passphrase() { tr("mit dieser Passphrase", "with this passphrase") } else { tr("mit dem Schlüssel dieses Geräts", "with the key of this device") }}
                        {tr(" öffnen lässt.", ".")}
                    </p>
                    {(damage == Damage::Deleted).then(|| view! {
                        <button type="button" class="button" on:click=setup_instead>{trf!("{} neu einrichten", "Set up {} again", words.space)}</button>
                    })}
                </div>
            </Show>
            {move || error.get().map(|e| view! { <p class="banner banner--error" role="alert">{e}</p> })}
        </form>
        {(damage == Damage::Foreign).then(|| waiting_here(on_retry))}
    }
}

/// Someone in the space renewed its key: a new invitation brings the person
/// back in. If nobody did, the file was replaced; the repair is still there.
fn rekeyed_card<D: Doc>(
    gate: Gate<D>,
    entry: SpaceEntry,
    sha: Option<String>,
    on_retry: impl Fn() + Copy + Send + Sync + 'static,
    on_leave: Callback<()>,
) -> impl IntoView {
    let words = app().words();
    let title = trf!("{}: neuer Schlüssel", "{}: new key", space_name(&entry.label, &entry.id));
    let data = StoredValue::new((entry, sha));
    let repair = move |_| {
        let (entry, sha) = data.get_value();
        gate.phase.set(Phase::Damaged { entry, damage: Damage::Foreign, sha });
    };
    let leave = move |_| {
        if crate::browser::confirm(&trf!(
            "{} aus deinem Konto entfernen? Mit einer neuen Einladung kommst du wieder hinein.",
            "Remove {} from your account? You can come back with a new invitation.",
            words.this_space
        )) {
            on_leave.run(());
        }
    };
    view! {
        {waiting_here(on_retry)}
        <section class="card start-card stack">
            <h2>{title}</h2>
            <p class="muted">
                {tr("Jemand, der dabei ist, hat den Schlüssel ", "A member has renewed the key ")} {words.of_space} {tr(" erneuert. Dein bisheriger öffnet ", ". Your previous one no longer opens ")}
                {words.content} {tr(" nicht mehr. Wartet oben kein neuer auf dich, bist du vielleicht nicht mehr dabei.", ". If no new one is waiting for you above, you may no longer be a member.")}
            </p>
            {ask_for_invitation()}
            <div class="button-row">
                <button type="button" class="button button--ghost" on:click=leave>{tr("Aus meinem Konto entfernen", "Remove from my account")}</button>
            </div>
            <p class="muted">
                {tr("Hat das niemand von euch getan? Dann wurde die Datei ersetzt. ", "Did none of you do this? Then the file was replaced. ")}
                <button type="button" class="link-button" on:click=repair>{tr("Aus dem Verlauf wiederherstellen", "Restore from the history")}</button>
            </p>
        </section>
    }
}

/// A space one of its people deleted: remove it from this device, or bring it back.
fn gone_card<D: Doc>(gate: Gate<D>, entry: SpaceEntry, sha: Option<String>, on_leave: Callback<()>) -> impl IntoView {
    let words = app().words();
    let title = trf!("«{}» wurde gelöscht", "“{}” was deleted", space_name(&entry.label, &entry.id));
    let data = StoredValue::new((entry, sha));
    let undo = move |_| {
        let (entry, sha) = data.get_value();
        gate.phase.set(Phase::Damaged { entry, damage: Damage::DeletedOnPurpose, sha });
    };
    view! {
        <section class="card start-card stack">
            <h2>{title}</h2>
            <p class="muted">
                {tr("Jemand, der dabei war, hat ", "Someone who was a member has deleted ")} {words.content} {tr(" für alle gelöscht. Entferne den Eintrag von diesem Gerät. ", " for everyone. Remove the entry from this device. ")}
                {tr("War das ein Versehen, lässt sich die letzte Version zurückholen.", "If that was a mistake, the last version can be brought back.")}
            </p>
            <div class="button-row">
                <button type="button" class="button button--primary" on:click=move |_| on_leave.run(())>
                    {tr("Von diesem Gerät entfernen", "Remove from this device")}
                </button>
                <button type="button" class="button button--ghost" on:click=undo>{tr("Wiederherstellen …", "Restore …")}</button>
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
        unlock: StoredValue::new(false),
    };
    let known = StoredValue::new(known);
    let check = move || {
        gate.phase.set(Phase::Loading);
        let store = gate.store.get_value();
        let known = known.get_value();
        let unlock = gate.unlock.get_value();
        gate.unlock.set_value(false);
        spawn_local(async move {
            // A space this device has a copy of shows at once; the repository is checked meanwhile.
            // Not when another way in was asked for: that goes through the check.
            let mut shown = false;
            if !unlock {
                let entry = SpaceEntry { id: known.id.clone(), label: known.label.clone() };
                if let Ok(Phase::Ready(opened)) = from_copy::<D>(&store, entry).await {
                    shown = gate
                        .phase
                        .try_set(Phase::Ready(Opened { offline: false, from_copy: true, ..opened }))
                        .is_none();
                }
            }
            let phase = resolve::<D>(&store, &known, unlock).await.unwrap_or_else(|error| Phase::Error {
                access_problem: matches!(error, Error::Access),
                message: if error == Error::Offline {
                    trf!(
                        "Keine Verbindung. {} ist auf diesem Gerät noch nicht für unterwegs gesichert: Öffne ihn einmal mit Verbindung, dann geht es auch ohne.", "No connection. {} is not stored on this device for use on the go yet: open it once with a connection, then it also works without.",
                        app().words().this_space
                    )
                } else {
                    error.to_string()
                },
            });
            // Already shown: the editor gets the newest state itself and says when the
            // connection is missing. Only what the copy cannot answer replaces it.
            if shown && matches!(phase, Phase::Ready(_) | Phase::Error { access_problem: false, .. }) {
                return;
            }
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
        // Shown only if it takes a while, so a short wait does not flash.
        Phase::Loading => view! { <p class="muted loading-note">{tr("Lade …", "Loading …")}</p> }.into_any(),
        Phase::Error { message, access_problem } => view! {
            <section class="card start-card">
                <h2>{tr("Das hat nicht geklappt", "That did not work")}</h2>
                <p class="banner banner--error" role="alert">{message}</p>
                {access_problem.then(|| super::access::renew_form(true))}
                <div class="button-row">
                    <button type="button" class="button button--primary" on:click=move |_| check()>{tr("Erneut versuchen", "Try again")}</button>
                    <button type="button" class="button button--ghost" on:click=move |_| on_leave.run(())>
                        {if access_problem { tr("Von diesem Gerät entfernen", "Remove from this device") } else { tr("Zurück", "Back") }}
                    </button>
                </div>
            </section>
        }
        .into_any(),
        Phase::Setup(entry) => setup_form(gate, entry, starter, check).into_any(),
        Phase::Unlock { entry, file, sha } => unlock_form(gate, entry, file, sha, check).into_any(),
        Phase::Damaged { entry, damage: Damage::Rekeyed, sha } => {
            rekeyed_card(gate, entry, sha, check, on_leave).into_any()
        }
        Phase::Damaged { entry, damage, sha } => {
            let id = entry.id.clone();
            let unlock_instead = move || {
                // A new key, or the file was replaced but the user knows its passphrase:
                // forget this device's key and ask for an invitation or the passphrase.
                let id = id.clone();
                spawn_local(async move {
                    clear_key(&id).await;
                    gate.unlock.set_value(true);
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
