//! From the device's access to an open household: checks it against the signed
//! registry, then sets it up, unlocks it, repairs it or opens it.

use std::rc::Rc;

use leptos::prelude::*;
use leptos::task::spawn_local;
use mahlzeiten_core::links::DeviceAccess;
use mahlzeiten_core::storage::crypto::{DEFAULT_ITERATIONS, new_kdf_params};
use mahlzeiten_core::storage::household::{
    Household, HouseholdFile, Synced, create_household, find_restorable, household_path, open_household_file,
    parse_household_file, restore_household,
};
use mahlzeiten_core::storage::registry::{RegistryEntry, load_registry};
use mahlzeiten_core::storage::{Crypto, DataStore, Error, KdfParams};
use mahlzeiten_core::{create_empty_plan, create_example_plan};
use web_sys::CryptoKey;

use super::shared_workspace::SharedWorkspace;
use crate::browser::now_iso;
use crate::device::{
    StoredKey, clear_key, load_cached_registry, load_key, load_seen_revision, store_cached_registry, store_key,
};
use crate::store::{Store, admin_public_key, open_data_store};
use crate::web_crypto::WebCrypto;

pub const MIN_PASSPHRASE: usize = 10;

/// What is wrong with the household's file. Anyone with a token for the data
/// repository can delete or overwrite it; the history still holds the real versions.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Damage {
    /// The file is gone.
    Deleted,
    /// The file is not a household file.
    Invalid,
    /// The file does not open with the key this device remembers.
    Foreign,
    /// The file is older than a version this device has seen.
    Rollback,
}

impl Damage {
    fn text(self) -> &'static str {
        match self {
            Damage::Deleted => "Die Datei eures Haushalts wurde aus dem Repository gelöscht.",
            Damage::Invalid => "Die Datei eures Haushalts im Repository ist beschädigt.",
            Damage::Foreign => {
                "Die Datei eures Haushalts lässt sich mit dem auf diesem Gerät gespeicherten Schlüssel nicht mehr öffnen – sie wurde ersetzt."
            }
            Damage::Rollback => {
                "Im Repository liegt eine ältere Version eures Plans als die, die dieses Gerät schon kannte – jemand hat sie zurückgesetzt."
            }
        }
    }
}

#[derive(Clone)]
enum Phase {
    Loading,
    Error { message: String, access_problem: bool },
    Setup(RegistryEntry),
    Unlock { entry: RegistryEntry, file: HouseholdFile, sha: String },
    Damaged { entry: RegistryEntry, damage: Damage, sha: Option<String> },
    Ready { entry: RegistryEntry, household: Household<CryptoKey>, synced: Synced },
}

async fn resolve(store: &Store, access: &DeviceAccess) -> Result<Phase, Error> {
    let admin = WebCrypto.import_verify_key(&admin_public_key()).await?;
    let cached = load_cached_registry();
    let Some(registry) = load_registry(store, &WebCrypto, &admin, cached.as_deref()).await? else {
        return Ok(Phase::Error { message: "Es gibt noch kein Haushaltsverzeichnis.".into(), access_problem: false });
    };
    store_cached_registry(&registry.text);
    let Some(entry) = registry.households.into_iter().find(|h| h.id == access.household_id) else {
        return Ok(Phase::Error {
            message: "Dieser Haushalt ist nicht (mehr) freigegeben. Bitte um einen neuen Einladungslink.".into(),
            access_problem: true,
        });
    };

    let path = household_path(&entry.id);
    let Some(remote) = store.read(&path).await? else {
        let ever_existed = !store.history(&path, 1).await?.is_empty();
        return Ok(if ever_existed {
            Phase::Damaged { entry, damage: Damage::Deleted, sha: None }
        } else {
            Phase::Setup(entry)
        });
    };
    let file = match parse_household_file(&remote.text, &entry.id) {
        Ok(file) => file,
        Err(Error::InvalidHouseholdFile(_)) => {
            return Ok(Phase::Damaged { entry, damage: Damage::Invalid, sha: Some(remote.sha) });
        }
        Err(error) => return Err(error),
    };

    let Some(stored) = load_key(&entry.id).await else { return Ok(Phase::Unlock { entry, file, sha: remote.sha }) };
    // This device opened the household before: the file must still open with the same key and must not be older.
    if stored.salt != file.kdf.salt {
        return Ok(Phase::Damaged { entry, damage: Damage::Foreign, sha: Some(remote.sha) });
    }
    let household = Household { id: entry.id.clone(), key: stored.key };
    let seen = load_seen_revision(&entry.id, &file.kdf.salt);
    match open_household_file(&WebCrypto, &household, &file, &remote.sha, seen).await {
        Ok(synced) => Ok(Phase::Ready { entry, household, synced }),
        Err(Error::Decryption) => Ok(Phase::Damaged { entry, damage: Damage::Foreign, sha: Some(remote.sha) }),
        Err(Error::Rollback { .. }) => Ok(Phase::Damaged { entry, damage: Damage::Rollback, sha: Some(remote.sha) }),
        Err(error) => Err(error),
    }
}

/// Without IndexedDB the passphrase is asked each time.
async fn remember(household_id: &str, kdf: &KdfParams, key: &CryptoKey) {
    store_key(household_id, &kdf.salt, key).await;
}

/// Household keys are not Send, so the phase is a local signal.
#[derive(Clone, Copy)]
struct Gate {
    phase: RwSignal<Phase, LocalStorage>,
    store: StoredValue<Rc<Store>, LocalStorage>,
}

#[component]
fn UnlockForm(gate: Gate, entry: RegistryEntry, file: HouseholdFile, sha: String) -> impl IntoView {
    let failed = RwSignal::new(false);
    let passphrase = RwSignal::new(String::new());
    let busy = RwSignal::new(false);
    let error = RwSignal::new(None::<String>);
    let title = format!("{} entsperren", entry.label);
    let data = StoredValue::new((entry, file, sha));

    let submit = move |ev: leptos::ev::SubmitEvent| {
        ev.prevent_default();
        busy.set(true);
        error.set(None);
        let (entry, file, sha) = data.get_value();
        let phrase = passphrase.get_untracked();
        spawn_local(async move {
            let result = async {
                let key = WebCrypto.derive_key(&phrase, &file.kdf).await?;
                let household = Household { id: entry.id.clone(), key: key.clone() };
                let seen = load_seen_revision(&entry.id, &file.kdf.salt);
                match open_household_file(&WebCrypto, &household, &file, &sha, seen).await {
                    Ok(synced) => {
                        remember(&entry.id, &file.kdf, &key).await;
                        gate.phase.set(Phase::Ready { entry: entry.clone(), household, synced });
                        Ok(())
                    }
                    Err(Error::Rollback { .. }) => {
                        // The passphrase is right; the repair needs the key.
                        remember(&entry.id, &file.kdf, &key).await;
                        gate.phase.set(Phase::Damaged {
                            entry: entry.clone(),
                            damage: Damage::Rollback,
                            sha: Some(sha.clone()),
                        });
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
            <p class="muted">"Gib die Passphrase eures Haushalts ein. Dieses Gerät merkt sie sich danach."</p>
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

#[component]
fn SetupForm(gate: Gate, entry: RegistryEntry, #[prop(into)] on_exists: Callback<()>) -> impl IntoView {
    let passphrase = RwSignal::new(String::new());
    let repeat = RwSignal::new(String::new());
    let examples = RwSignal::new(true);
    let busy = RwSignal::new(false);
    let error = RwSignal::new(None::<String>);
    let too_short = move || passphrase.with(|p| p.chars().count() < MIN_PASSPHRASE);
    let mismatch = move || repeat.with(|r| !r.is_empty() && *r != passphrase.get());
    let title = format!("{} einrichten", entry.label);
    let entry = StoredValue::new(entry);

    let submit = move |ev: leptos::ev::SubmitEvent| {
        ev.prevent_default();
        if too_short() || passphrase.get_untracked() != repeat.get_untracked() {
            return;
        }
        busy.set(true);
        error.set(None);
        let entry = entry.get_value();
        let (phrase, with_examples) = (passphrase.get_untracked(), examples.get_untracked());
        let store = gate.store.get_value();
        spawn_local(async move {
            let result = async {
                let kdf = new_kdf_params(&WebCrypto, DEFAULT_ITERATIONS);
                let key = WebCrypto.derive_key(&phrase, &kdf).await?;
                let household = Household { id: entry.id.clone(), key: key.clone() };
                let plan = if with_examples { create_example_plan() } else { create_empty_plan() };
                let synced = create_household(&*store, &WebCrypto, &household, &kdf, plan, &now_iso()).await?;
                remember(&entry.id, &kdf, &key).await;
                gate.phase.set(Phase::Ready { entry: entry.clone(), household, synced });
                Ok::<_, Error>(())
            }
            .await;
            match result {
                Err(Error::Conflict) => on_exists.run(()), // someone else set it up meanwhile: unlock instead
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
                "Wählt eine Passphrase für euren Haushalt. Damit wird euer Plan verschlüsselt, bevor er gespeichert wird – "
                "ohne sie kann ihn niemand lesen, auch nicht der Admin. Wer sie vergisst, kommt nicht mehr an die Daten: "
                "Legt sie in einem Passwortmanager ab."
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
            <label class="checkbox">
                <input type="checkbox" prop:checked=move || examples.get() on:change=move |ev| examples.set(event_target_checked(&ev)) />
                "Mit Beispielgerichten starten"
            </label>
            <button type="submit" class="button button--primary"
                disabled=move || busy.get() || too_short() || passphrase.get() != repeat.get()>
                {move || if busy.get() { "Richte ein …" } else { "Haushalt einrichten" }}
            </button>
            {move || error.get().map(|e| view! { <p class="banner banner--error" role="alert">{e}</p> })}
        </form>
    }
}

/// Brings back the newest genuine version from the repository's history.
#[component]
fn RepairForm(
    gate: Gate,
    entry: RegistryEntry,
    damage: Damage,
    sha: Option<String>,
    #[prop(into)] on_retry: Callback<()>,
    #[prop(into)] on_unlock_instead: Callback<()>,
) -> impl IntoView {
    // None while loading; Some(None) if this device has no key.
    let stored = RwSignal::new_local(None::<Option<StoredKey>>);
    let passphrase = RwSignal::new(String::new());
    let busy = RwSignal::new(false);
    let error = RwSignal::new(None::<String>);
    let nothing_found = RwSignal::new(false);
    let title = format!("{}: Daten wiederherstellen", entry.label);
    let data = StoredValue::new((entry, sha));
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
                let Some(found) = find_restorable(&*store, &WebCrypto, &entry.id, key_for).await? else {
                    nothing_found.try_set(true);
                    return Ok(());
                };
                let synced = restore_household(&*store, &WebCrypto, &found, sha.as_deref()).await?;
                remember(&entry.id, &found.kdf, &found.household.key).await;
                gate.phase.set(Phase::Ready { entry: entry.clone(), household: found.household, synced });
                Ok::<_, Error>(())
            }
            .await;
            match result {
                Err(Error::Conflict) => on_retry.run(()), // changed meanwhile: look again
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
            <p class="muted">
                "Jemand mit Zugang zum Daten-Repository hat das getan – lesen konnte er euren Plan nicht. Jede gespeicherte "
                "Version ist im Verlauf erhalten: Die App sucht die neuste, die sich mit eurem Schlüssel öffnen lässt, und "
                "macht sie wieder zur aktuellen. Sag dem Admin Bescheid."
            </p>
            <Show when=needs_passphrase>
                <label class="field">
                    <span class="field__label">"Passphrase eures Haushalts"</span>
                    <input type="password" autocomplete="current-password" autofocus
                        prop:value=move || passphrase.get() on:input=move |ev| passphrase.set(event_target_value(&ev)) />
                </label>
            </Show>
            <div class="button-row">
                <button type="submit" class="button button--primary"
                    disabled=move || busy.get() || !loaded() || (needs_passphrase() && passphrase.with(String::is_empty))>
                    {move || if busy.get() { "Suche im Verlauf …" } else { "Neuste gültige Version wiederherstellen" }}
                </button>
                {(damage == Damage::Foreign).then(|| view! {
                    <button type="button" class="button button--ghost" on:click=move |_| on_unlock_instead.run(())>
                        "Mit Passphrase entsperren"
                    </button>
                })}
            </div>
            <Show when=move || nothing_found.get()>
                <div class="banner banner--error" role="alert">
                    <p>
                        "Im Verlauf ist keine Version, die sich "
                        {move || if needs_passphrase() { "mit dieser Passphrase" } else { "mit dem Schlüssel dieses Geräts" }}
                        " öffnen lässt."
                    </p>
                    {(damage == Damage::Deleted).then(|| view! {
                        <button type="button" class="button" on:click=setup_instead>"Haushalt neu einrichten"</button>
                    })}
                </div>
            </Show>
            {move || error.get().map(|e| view! { <p class="banner banner--error" role="alert">{e}</p> })}
        </form>
    }
}

#[component]
pub fn HouseholdGate(
    access: DeviceAccess,
    /// Log out on this device.
    #[prop(into)]
    on_leave: Callback<()>,
    /// Back to the start page, staying logged in.
    #[prop(into)]
    on_home: Callback<()>,
) -> impl IntoView {
    let gate = Gate {
        phase: RwSignal::new_local(Phase::Loading),
        store: StoredValue::new_local(open_data_store(&access.token)),
    };
    let access = StoredValue::new(access);
    let check = move || {
        gate.phase.set(Phase::Loading);
        let store = gate.store.get_value();
        let access = access.get_value();
        spawn_local(async move {
            let phase = resolve(&store, &access).await.unwrap_or_else(|error| Phase::Error {
                access_problem: matches!(error, Error::Access),
                message: error.to_string(),
            });
            gate.phase.try_set(phase);
        });
    };
    check();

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
                        {if access_problem { "Anderen Einladungslink verwenden" } else { "Zurück" }}
                    </button>
                </div>
            </section>
        }
        .into_any(),
        Phase::Setup(entry) => view! { <SetupForm gate entry on_exists=move || check() /> }.into_any(),
        Phase::Unlock { entry, file, sha } => view! { <UnlockForm gate entry file sha /> }.into_any(),
        Phase::Damaged { entry, damage, sha } => {
            let id = entry.id.clone();
            view! {
                <RepairForm gate entry damage sha on_retry=move || check()
                    on_unlock_instead=move || {
                        // The file was replaced but the user knows its passphrase: forget this device's key and ask for it.
                        let id = id.clone();
                        spawn_local(async move {
                            clear_key(&id).await;
                            check();
                        });
                    } />
            }
            .into_any()
        }
        Phase::Ready { .. } => ().into_any(),
    }
    };

    // The workspace is only built once per opened household, not on every phase change.
    let ready = move || match gate.phase.get() {
        Phase::Ready { entry, household, synced } => Some((entry, household, synced)),
        _ => None,
    };

    move || {
        match ready() {
        Some((entry, household, synced)) => view! {
            <SharedWorkspace store=gate.store.get_value() access=access.get_value() label=entry.label household initial=synced
                on_leave on_home />
        }
        .into_any(),
        None => view! {
            <main class="app app--narrow">
                <header class="header">
                    <div class="header__title">
                        <button type="button" class="button button--ghost" on:click=move |_| on_home.run(())>"← Start"</button>
                        <h1>"Mahlzeitenplan"</h1>
                    </div>
                </header>
                {content}
            </main>
        }
        .into_any(),
    }
    }
}
