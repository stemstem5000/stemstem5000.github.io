//! The admin area (#admin): hand out access. Each person gets their own token
//! for the data repository as a personal access link; with it, they create
//! their account and then their own spaces in every app. Nothing entered here
//! is stored.
//!
//! It also lists the app's spaces in the repository with their names (kept in
//! plain text in each file) and when each was last changed, to tell spaces in
//! use from forgotten ones, and the accounts.

use leptos::prelude::*;
use leptos::task::spawn_local;
use spaces_core::account::{ACCOUNTS_DIR, AccountFile, account_path, list_accounts, parse_account_file};
use spaces_core::invites::forget_person;
use spaces_core::dates::{format_swiss_date, parse_swiss_date};
use spaces_core::links::{AccessGrant, MAX_PERSON_NAME, SpaceRequest, access_link};
use spaces_core::restore::{Removed, find_removed, restore_removed};
use spaces_core::space::{SPACES_DIR, list_spaces, listed_name, space_path};
use spaces_core::{DataStore, Error};
use wasm_bindgen::JsCast;

use crate::account::{AdminCheck, check_admin};
use crate::browser::{app_url, can_share, confirm, copy_to_clipboard, format_date_time, share};
use crate::config::{SpaceApp, app};
use crate::device::{known_spaces, load_access_of};
use crate::store::{open_account_store, open_data_store_of};

fn select_on_focus(ev: leptos::ev::FocusEvent) {
    if let Some(t) = ev.target().and_then(|t| t.dyn_into::<web_sys::HtmlTextAreaElement>().ok()) {
        t.select();
    }
}

#[component]
fn CopyField(label: &'static str, #[prop(into)] value: Signal<String>, share_title: String) -> impl IntoView {
    let copied = RwSignal::new(false);
    let copy = move |_| {
        let text = value.get_untracked();
        spawn_local(async move {
            if copy_to_clipboard(&text).await {
                copied.try_set(true);
            }
        });
    };
    let send = move |_| {
        let url = value.get_untracked();
        let title = share_title.clone();
        spawn_local(async move {
            let _ = share(&title, None, &url).await;
        });
    };
    view! {
        <label class="field">
            <span class="field__label">{label}</span>
            <textarea class="invite-link" readonly rows="3" prop:value=move || value.get() on:focus=select_on_focus></textarea>
        </label>
        <div class="button-row">
            <button type="button" class="button copy-button" on:click=copy>
                {move || if copied.get() { "Kopiert ✓" } else { "Kopieren" }}
            </button>
            {can_share().then(|| view! { <button type="button" class="button button--ghost" on:click=send>"Teilen …"</button> })}
        </div>
    }
}

/// A space in the repository, as far as the admin can see it.
#[derive(Clone, Debug, PartialEq)]
struct Listed {
    id: String,
    /// When its file last changed, ISO 8601; empty if unknown.
    changed: String,
    /// Who changed it last, as their device names them; empty if unknown.
    changed_by: String,
    /// Its name in plain text in the file, else the one this device knows;
    /// None for files from before names were listed, until someone opens the space.
    name: Option<String>,
    /// Whether this device knows the space.
    known: bool,
}

async fn list_all(app: &'static SpaceApp, token: &str) -> Result<Vec<Listed>, Error> {
    let store = open_data_store_of(app, token);
    let known = known_spaces(app);
    let mut listed = Vec::new();
    for id in list_spaces(&*store).await? {
        let last = store.history(&space_path(&id), 1).await?.into_iter().next().unwrap_or_default();
        let known_label = known.get(&id).map(|k| k.label.clone()).filter(|l| !l.is_empty());
        let file = store.read(&space_path(&id)).await?;
        let name = file.as_ref().and_then(|f| listed_name(&f.text)).or(known_label);
        listed.push(Listed { known: known.contains(&id), id, changed: last.date, changed_by: last.author, name });
    }
    // Newest first; ISO dates sort as text.
    listed.sort_by(|a, b| b.changed.cmp(&a.changed));
    Ok(listed)
}

/// Removes the file. Its people see that it is gone and can bring it back from the history.
async fn remove_space(app: &'static SpaceApp, token: &str, id: &str) -> Result<(), Error> {
    let store = open_data_store_of(app, token);
    let path = space_path(id);
    let Some(file) = store.read(&path).await? else { return Ok(()) };
    store.remove(&path, &file.sha, &format!("Bereich {id} vom Admin gelöscht")).await
}

/// The spaces of `app` in the repository, for cleaning up. Uses `token`, or
/// this device's access if it is empty.
#[component]
pub fn SpaceOverview(
    app: &'static SpaceApp,
    #[prop(into)] token: Signal<String>,
    /// Heading instead of «Budgets im Repository»; the explanation is then left
    /// out (the page around it gives it once for all apps).
    #[prop(optional, into)]
    heading: Option<String>,
    /// Loads the list at once if a token is known, and again whenever it changes.
    #[prop(optional, into)]
    refresh: Option<Signal<u32>>,
) -> impl IntoView {
    let words = app.words;
    let explain = heading.is_none();
    let heading = heading.unwrap_or_else(|| format!("{} im Repository", words.spaces));
    let spaces = RwSignal::new(None::<Vec<Listed>>);
    let busy = RwSignal::new(false);
    let error = RwSignal::new(None::<String>);
    // The token entered above, or else this device's access.
    let token_to_use = move || {
        let entered = token.get_untracked().trim().to_owned();
        if entered.is_empty() { load_access_of(app) } else { Some(entered) }
    };
    let load = move || {
        let Some(token) = token_to_use() else {
            error.set(Some("Füge oben einen Token ein.".into()));
            return;
        };
        busy.set(true);
        error.set(None);
        spawn_local(async move {
            match list_all(app, &token).await {
                Ok(list) => {
                    spaces.try_set(Some(list));
                }
                Err(e) => {
                    error.try_set(Some(e.to_string()));
                }
            }
            busy.try_set(false);
        });
    };
    let delete = move |entry: Listed| {
        let name = entry.name.clone().unwrap_or_else(|| entry.id.clone());
        if !confirm(&format!(
            "«{name}» aus dem Repository löschen? Wer dabei ist, sieht danach, dass die Datei fehlt, und kann sie aus dem Verlauf zurückholen."
        )) {
            return;
        }
        let Some(token) = token_to_use() else { return };
        spawn_local(async move {
            match remove_space(app, &token, &entry.id).await {
                Ok(()) => {
                    spaces.try_update(|l| {
                        if let Some(l) = l {
                            l.retain(|s| s.id != entry.id);
                        }
                    });
                }
                Err(e) => {
                    error.try_set(Some(e.to_string()));
                }
            }
        });
    };

    if let Some(refresh) = refresh {
        Effect::new(move |_| {
            refresh.track();
            if token_to_use().is_some() {
                load();
            }
        });
    }

    view! {
        <section class="card stack">
            <h2>{heading}</h2>
            <p class="muted" hidden=!explain>
                "Mit Namen und letzter Änderung. «Name noch unbekannt» heisst: seit der Umstellung noch nie "
                "geöffnet. Lange Unverändertes ist meist ein vergessener Versuch. Wer dabei ist, kann selbst unter "
                "«Mehr» löschen."
            </p>
            <div class="button-row">
                <button type="button" class="button" on:click=move |_| load() disabled=move || busy.get()>
                    {move || if busy.get() { "Lade …" } else if spaces.with(Option::is_some) { "Neu laden" } else { "Anzeigen" }}
                </button>
            </div>
            {move || error.get().map(|e| view! { <p class="banner banner--error" role="alert">{e}</p> })}
            {move || spaces.get().map(|list| if list.is_empty() {
                view! { <p class="muted">"Keine."</p> }.into_any()
            } else {
                view! {
                    <ul class="space-overview">
                        {list.into_iter().map(|entry| {
                            let changed = if entry.changed.is_empty() { "unbekannt".to_owned() } else { format_date_time(&entry.changed) };
                            let label = match entry.name.clone() {
                                Some(name) => format!("«{name}»"),
                                None => "Name noch unbekannt".to_owned(),
                            };
                            let by = if entry.changed_by.is_empty() { String::new() } else { format!(" von {}", entry.changed_by) };
                            let on_device = if entry.known { " · auf diesem Gerät" } else { "" };
                            let id = entry.id.clone();
                            view! {
                                <li class="space-overview__item">
                                    <div>
                                        <strong>{label}</strong>
                                        <div class="muted">"Zuletzt geändert: " {changed} {by} {on_device} " · " <code>{id}</code></div>
                                    </div>
                                    <button type="button" class="button button--ghost button--danger"
                                        on:click=move |_| delete(entry.clone())>"Löschen"</button>
                                </li>
                            }
                        }).collect_view()}
                    </ul>
                }.into_any()
            })}
            <RemovedOverview app kind=RemovedKind::Spaces token on_restored=move |()| load() />
        </section>
    }
}

/// What a list of removed files is about.
#[derive(Clone, Copy, PartialEq, Eq)]
enum RemovedKind {
    Spaces,
    Accounts,
}

impl RemovedKind {
    fn dir(self) -> &'static str {
        match self {
            Self::Spaces => SPACES_DIR,
            Self::Accounts => ACCOUNTS_DIR,
        }
    }

    fn store(self, app: &'static SpaceApp, token: &str) -> std::rc::Rc<crate::store::Store> {
        match self {
            Self::Spaces => open_data_store_of(app, token),
            Self::Accounts => open_account_store(app, token),
        }
    }

    /// How the admin recognizes it; None for other files in the folder.
    fn label(self, removed: &Removed) -> Option<String> {
        let stem = removed.name.strip_suffix(".json").filter(|s| !s.is_empty() && !s.contains('.'))?;
        Some(match self {
            Self::Spaces => listed_name(&removed.text).map_or_else(|| stem.to_owned(), |n| format!("«{n}»")),
            Self::Accounts => stem.to_owned(),
        })
    }
}

/// Removed spaces or accounts, to bring back. Loaded only when asked: on
/// GitHub it reads the folder's history.
#[component]
fn RemovedOverview(
    app: &'static SpaceApp,
    kind: RemovedKind,
    #[prop(into)] token: Signal<String>,
    /// Called after something came back, to reload the list above.
    #[prop(into)]
    on_restored: Callback<()>,
) -> impl IntoView {
    let removed = RwSignal::new(None::<Vec<(String, Removed)>>);
    let busy = RwSignal::new(false);
    let error = RwSignal::new(None::<String>);
    let token_to_use = move || {
        let entered = token.get_untracked().trim().to_owned();
        if entered.is_empty() { load_access_of(app) } else { Some(entered) }
    };
    let load = move || {
        let Some(token) = token_to_use() else {
            error.set(Some("Füge oben einen Token ein.".into()));
            return;
        };
        busy.set(true);
        error.set(None);
        spawn_local(async move {
            let store = kind.store(app, &token);
            match find_removed(&*store, kind.dir()).await {
                Ok(list) => {
                    let labelled = list.into_iter().filter_map(|r| kind.label(&r).map(|l| (l, r))).collect();
                    removed.try_set(Some(labelled));
                }
                Err(e) => {
                    error.try_set(Some(e.to_string()));
                }
            }
            busy.try_set(false);
        });
    };
    let restore = move |label: String, entry: Removed| {
        if !confirm(&format!("{label} wiederherstellen, wie es vor dem Löschen war?")) {
            return;
        }
        let Some(token) = token_to_use() else { return };
        spawn_local(async move {
            let store = kind.store(app, &token);
            match restore_removed(&*store, &entry).await {
                Ok(()) => {
                    removed.try_update(|l| {
                        if let Some(l) = l {
                            l.retain(|(_, r)| r.name != entry.name);
                        }
                    });
                    on_restored.run(());
                }
                Err(Error::Conflict) => {
                    error.try_set(Some(format!("{label} gibt es inzwischen wieder.")));
                }
                Err(e) => {
                    error.try_set(Some(e.to_string()));
                }
            }
        });
    };
    view! {
        <div class="stack removed-overview">
            <div class="button-row">
                <button type="button" class="button button--ghost" on:click=move |_| load() disabled=move || busy.get()>
                    {move || if busy.get() { "Suche im Verlauf …" } else { "Gelöschte anzeigen" }}
                </button>
            </div>
            {move || error.get().map(|e| view! { <p class="banner banner--error" role="alert">{e}</p> })}
            {move || removed.get().map(|list| if list.is_empty() {
                view! { <p class="muted">"Nichts Gelöschtes gefunden."</p> }.into_any()
            } else {
                view! {
                    <ul class="space-overview">
                        {list.into_iter().map(|(label, entry)| {
                            let when = if entry.removed.date.is_empty() { "unbekannt".to_owned() } else { format_date_time(&entry.removed.date) };
                            let by = if entry.removed.author.is_empty() { String::new() } else { format!(" von {}", entry.removed.author) };
                            let shown = label.clone();
                            view! {
                                <li class="space-overview__item">
                                    <div>
                                        <strong>{shown}</strong>
                                        <div class="muted">"Gelöscht: " {when} {by}</div>
                                    </div>
                                    <button type="button" class="button button--ghost"
                                        on:click=move |_| restore(label.clone(), entry.clone())>"Wiederherstellen"</button>
                                </li>
                            }
                        }).collect_view()}
                    </ul>
                    <p class="muted">"Zurück kommt die letzte Version vor dem Löschen, so verschlüsselt, wie sie war."</p>
                }.into_any()
            })}
        </div>
    }
}

/// A personal access link: the person's own token, when it expires, and a
/// suggestion for their username.
#[component]
pub fn AccessLinkForm(
    /// Address the link opens, e.g. the home screen or an app.
    base: String,
    /// `owner/name` of the data repository.
    repo: String,
    #[prop(into)] share_title: String,
    token: RwSignal<String>,
    person: RwSignal<String>,
) -> impl IntoView {
    // The expiry as typed (TT.MM.JJJJ), or none at all: GitHub allows tokens without an end.
    let expires_text = RwSignal::new(String::new());
    let never_expires = RwSignal::new(false);
    let expires = Signal::derive(move || expires_text.with(|t| parse_swiss_date(t)));
    let expiry_error = move || {
        let text = expires_text.get();
        (!never_expires.get() && !text.trim().is_empty() && expires.get().is_none())
            .then_some("Bitte als Datum eingeben, z. B. 31.12.2027.")
    };
    let expiry_settled = move || never_expires.get() || expires.get().is_some();
    let link = Signal::derive(move || {
        let grant = AccessGrant {
            token: token.get(),
            expires: if never_expires.get() { None } else { expires.get() },
            name: Some(person.get()).filter(|n| !n.trim().is_empty()),
        };
        access_link(&grant, &base)
    });
    let has_token = move || !token.with(|t| t.trim().is_empty());
    let link_ready = move || has_token() && expiry_settled();
    view! {
        <section class="card stack">
            <h2>"Zugang geben"</h2>
            <p class="muted">
                "Jede Person bekommt ihren eigenen Token als persönlichen Zugangslink. Damit legt sie einmal ihr Konto "
                "an (Benutzername und Passkey) und danach eigene Bereiche, in allen Apps. Lesen kann sie nur Bereiche, "
                "zu denen sie eingeladen ist. Auf neuen Geräten meldet sie sich danach mit dem Passkey an, ohne Link."
            </p>
            <ol class="steps">
                <li>
                    <a href="https://github.com/settings/personal-access-tokens/new" target="_blank" rel="noopener noreferrer">
                        "Token auf GitHub erstellen"
                    </a>
                    ": Fine-grained, nur Repository " <code>{repo.clone()}</code>
                    ", Berechtigung «Contents: Read and write». Ein Token pro Person, als Namen am besten ihren."
                </li>
                <li>"Token, Ablaufdatum (oder «Läuft nicht ab») und Name hier eintragen und den Link der Person schicken."</li>
            </ol>
            <label class="field">
                <span class="field__label">"Token für " {repo}</span>
                <input type="password" autocomplete="off" spellcheck="false"
                    placeholder=if cfg!(debug_assertions) { "Entwicklung: dev" } else { "github_pat_…" }
                    prop:value=move || token.get() on:input=move |ev| token.set(event_target_value(&ev)) />
            </label>
            <div class="field" class:field--invalid=move || expiry_error().is_some()>
                <span class="field__label">"Läuft ab am (wie auf GitHub gewählt)"</span>
                <Show when=move || !never_expires.get()>
                    <input inputmode="decimal" autocomplete="off"
                        placeholder="TT.MM.JJJJ" aria-label="Läuft ab am"
                        aria-invalid=move || expiry_error().is_some().to_string()
                        prop:value=move || expires_text.get() on:input=move |ev| expires_text.set(event_target_value(&ev)) />
                </Show>
                <label class="checkbox">
                    <input type="checkbox" prop:checked=move || never_expires.get()
                        on:change=move |ev| never_expires.set(event_target_checked(&ev)) />
                    " Läuft nicht ab (auf GitHub «No expiration»)"
                </label>
                {move || expiry_error().map(|e| view! { <span class="field__error">{e}</span> })}
                <span class="field__hint">{move || if never_expires.get() {
                    "Der Zugang gilt, bis du den Token auf GitHub löschst.".to_owned()
                } else if let Some(day) = expires.get() {
                    format!("Gültig bis {}. Die App erinnert die Person einen Monat vorher, um einen neuen Link zu bitten.", format_swiss_date(&day))
                } else {
                    "Die App erinnert die Person einen Monat vorher, um einen neuen Link zu bitten.".to_owned()
                }}</span>
            </div>
            <label class="field">
                <span class="field__label">"Name der Person"</span>
                <input autocomplete="off" maxlength=MAX_PERSON_NAME.to_string() placeholder="z. B. anna"
                    prop:value=move || person.get() on:input=move |ev| person.set(event_target_value(&ev)) />
                <span class="field__hint">"Vorschlag für ihren Benutzernamen; sie kann einen anderen wählen."</span>
            </label>
            <Show when=move || has_token() && !expiry_settled()>
                <p class="muted">"Für den Link noch das Ablaufdatum eintragen oder «Läuft nicht ab» wählen."</p>
            </Show>
            <Show when=link_ready>
                <CopyField label="Zugangslink" value=link share_title=share_title.clone() />
                <p class="muted">
                    "Der Link enthält den Token: nur direkt an die Person schicken (z. B. Signal), nicht in Gruppen oder "
                    "öffentlich. Zugang entziehen: den Token auf GitHub löschen."
                </p>
            </Show>
        </section>
    }
}

/// How far an account is on the way from the password to passkeys. The file
/// shows it without opening anything.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum Stage {
    Unreadable,
    /// Not even the password works on new devices yet.
    NoLogin,
    PasswordOnly,
    Both(usize),
    PasskeysOnly(usize),
}

impl Stage {
    fn of(file: &AccountFile) -> Self {
        let login = file.login.as_ref().is_some_and(|l| l.is_published());
        match (file.wrapped_key.is_some(), file.passkeys.len()) {
            (false, count) if count > 0 => Self::PasskeysOnly(count),
            (_, 0) if login => Self::PasswordOnly,
            (_, 0) => Self::NoLogin,
            (_, count) => Self::Both(count),
        }
    }

    fn text(self) -> String {
        let passkeys = |count| if count == 1 { "1 Passkey".to_owned() } else { format!("{count} Passkeys") };
        match self {
            Self::Unreadable => "Datei nicht lesbar".into(),
            Self::NoLogin => "Anmeldung noch nicht eingerichtet".into(),
            Self::PasswordOnly => "Nur Passwort".into(),
            Self::Both(count) => format!("Passwort und {}", passkeys(count)),
            Self::PasskeysOnly(count) => format!("✓ Ganz umgestellt: {}, kein Passwort", passkeys(count)),
        }
    }
}

/// An account in the repository: who, since when, how many tokens, and how it signs in.
#[derive(Clone, Debug, PartialEq)]
struct ListedAccount {
    username: String,
    changed: String,
    changed_by: String,
    tokens: usize,
    stage: Stage,
}

async fn list_all_accounts(app: &'static SpaceApp, token: &str) -> Result<Vec<ListedAccount>, Error> {
    let store = open_account_store(app, token);
    let mut listed = Vec::new();
    for username in list_accounts(&*store).await? {
        let path = account_path(&username);
        let last = store.history(&path, 1).await?.into_iter().next().unwrap_or_default();
        let file = store.read(&path).await?.and_then(|file| parse_account_file(&file.text, &username).ok());
        let tokens = file.as_ref().map_or(0, |f| f.tokens.len());
        let stage = file.as_ref().map_or(Stage::Unreadable, Stage::of);
        listed.push(ListedAccount { username, changed: last.date, changed_by: last.author, tokens, stage });
    }
    // Those still to switch first.
    listed.sort_by_key(|a| a.stage);
    Ok(listed)
}

/// The accounts in the data repository. Deleting one takes away its keyring,
/// not its token (that is deleted on GitHub) and not its spaces.
#[component]
pub fn AccountOverview(
    app: &'static SpaceApp,
    #[prop(into)] token: Signal<String>,
    #[prop(optional, into)] refresh: Option<Signal<u32>>,
) -> impl IntoView {
    let accounts = RwSignal::new(None::<Vec<ListedAccount>>);
    let busy = RwSignal::new(false);
    let error = RwSignal::new(None::<String>);
    let token_to_use = move || {
        let entered = token.get_untracked().trim().to_owned();
        if entered.is_empty() { load_access_of(app) } else { Some(entered) }
    };
    let load = move || {
        let Some(token) = token_to_use() else {
            error.set(Some("Füge oben einen Token ein.".into()));
            return;
        };
        busy.set(true);
        error.set(None);
        spawn_local(async move {
            match list_all_accounts(app, &token).await {
                Ok(list) => {
                    accounts.try_set(Some(list));
                }
                Err(e) => {
                    error.try_set(Some(e.to_string()));
                }
            }
            busy.try_set(false);
        });
    };
    let delete = move |username: String| {
        if !confirm(&format!(
            "Konto «{username}» löschen? Die Person verliert ihren Schlüsselbund: Bereiche, die sie mit niemandem teilt, \
             kann danach niemand mehr öffnen. Kommt sie nur nicht mehr hinein, legt sie mit ihrem \
             Wiederherstellungsschlüssel selbst einen neuen Passkey an. Den Token löschst du auf GitHub."
        )) {
            return;
        }
        let Some(token) = token_to_use() else { return };
        spawn_local(async move {
            let store = open_account_store(app, &token);
            let path = account_path(&username);
            let result = match store.read(&path).await {
                Ok(Some(file)) => store.remove(&path, &file.sha, &format!("Konto {username} vom Admin gelöscht")).await,
                Ok(None) => Ok(()),
                Err(e) => Err(e),
            };
            match result {
                Ok(()) => {
                    let _ = forget_person(&*store, &username).await;
                    accounts.try_update(|l| {
                        if let Some(l) = l {
                            l.retain(|a| a.username != username);
                        }
                    });
                }
                Err(e) => {
                    error.try_set(Some(e.to_string()));
                }
            }
        });
    };
    if let Some(refresh) = refresh {
        Effect::new(move |_| {
            refresh.track();
            if token_to_use().is_some() {
                load();
            }
        });
    }
    view! {
        <section class="card stack">
            <h2>"Konten"</h2>
            <p class="muted">
                "Wer ein Konto angelegt hat (" <code>{format!("{ACCOUNTS_DIR}/")}</code>
                "), mit letzter Änderung. Was in einem Konto steht, kann nur die Person selbst lesen."
            </p>
            <div class="button-row">
                <button type="button" class="button" on:click=move |_| load() disabled=move || busy.get()>
                    {move || if busy.get() { "Lade …" } else if accounts.with(Option::is_some) { "Neu laden" } else { "Anzeigen" }}
                </button>
            </div>
            {move || error.get().map(|e| view! { <p class="banner banner--error" role="alert">{e}</p> })}
            {move || accounts.get().map(|list| if list.is_empty() {
                view! { <p class="muted">"Noch keine."</p> }.into_any()
            } else {
                let (all, done) = (list.len(), list.iter().filter(|a| matches!(a.stage, Stage::PasskeysOnly(_))).count());
                let started = list.iter().filter(|a| matches!(a.stage, Stage::Both(_))).count();
                view! {
                    <p>
                        {if done == all {
                            "Alle Konten sind ganz auf Passkeys umgestellt.".to_owned()
                        } else {
                            format!(
                                "Ganz auf Passkeys umgestellt: {done} von {all} Konten, {started} weitere haben einen \
                                 Passkey und noch ihr Passwort. Die App schlägt den nächsten Schritt von selbst vor."
                            )
                        }}
                    </p>
                    <ul class="space-overview">
                        {list.into_iter().map(|account| {
                            let state = account.stage.text();
                            let changed = if account.changed.is_empty() { "unbekannt".to_owned() } else { format_date_time(&account.changed) };
                            let by = if account.changed_by.is_empty() { String::new() } else { format!(" von {}", account.changed_by) };
                            let tokens = if account.tokens == 1 { "1 Token".to_owned() } else { format!("{} Tokens", account.tokens) };
                            let username = account.username.clone();
                            view! {
                                <li class="space-overview__item">
                                    <div>
                                        <strong>{account.username.clone()}</strong>
                                        <div class="muted">"Zuletzt geändert: " {changed} {by} " · " {tokens}</div>
                                        <div class="muted">{state}</div>
                                    </div>
                                    <button type="button" class="button button--ghost button--danger"
                                        on:click=move |_| delete(username.clone())>"Löschen"</button>
                                </li>
                            }
                        }).collect_view()}
                    </ul>
                }.into_any()
            })}
            <RemovedOverview app kind=RemovedKind::Accounts token on_restored=move |()| load() />
        </section>
    }
}

/// Shows its content only to an admin account (see [`check_admin`]).
#[component]
pub fn AdminGate(app: &'static SpaceApp, children: ChildrenFn) -> impl IntoView {
    let check = RwSignal::new(None::<Result<AdminCheck, String>>);
    spawn_local(async move {
        let result = check_admin(app).await.map_err(|e| e.to_string());
        check.try_set(Some(result));
    });
    move || {
        match check.get() {
        None => view! { <p class="muted">"Prüfe dein Konto …"</p> }.into_any(),
        Some(Ok(AdminCheck::Admin(_))) => children().into_any(),
        Some(Ok(AdminCheck::NotAdmin(user))) => view! {
            <section class="card stack">
                <h2>"Nur für Admins"</h2>
                <p class="muted">"Du bist als «" {user} "» angemeldet. Dieser Bereich ist für die Person, die die Apps betreut."</p>
            </section>
        }
        .into_any(),
        Some(Ok(AdminCheck::NotSignedIn)) => view! {
            <section class="card stack">
                <h2>"Nur für Admins"</h2>
                <p class="muted">"Melde dich in einer der Apps mit einem Admin-Konto an und öffne diese Seite dann noch einmal."</p>
            </section>
        }
        .into_any(),
        Some(Err(error)) => view! {
            <section class="card stack">
                <h2>"Konto nicht geprüft"</h2>
                <p class="banner banner--error" role="alert">{error}</p>
                <p class="muted">"Ohne Verbindung lässt sich nicht prüfen, ob du Admin bist. Versuch es später noch einmal."</p>
            </section>
        }
        .into_any(),
    }
    }
}

#[component]
pub fn AdminView(
    /// A request for access, opened from its link.
    request: Option<SpaceRequest>,
    /// The request was answered or dismissed.
    #[prop(into)]
    on_request_done: Callback<()>,
    #[prop(into)] on_back: Callback<()>,
) -> impl IntoView {
    let request = RwSignal::new(request);
    view! {
        <main class="app app--narrow">
            <header class="header">
                <div class="header__title">
                    <button type="button" class="button button--ghost" on:click=move |_| on_back.run(())>"← Zurück"</button>
                    <h1>"Admin"</h1>
                </div>
            </header>
            <AdminGate app=app()>
                <AdminContent request on_request_done />
            </AdminGate>
        </main>
    }
}

#[component]
fn AdminContent(request: RwSignal<Option<SpaceRequest>>, on_request_done: Callback<()>) -> impl IntoView {
    let token = RwSignal::new(String::new());
    // Whom the link is for: their requests name them.
    let person =
        RwSignal::new(request.with_untracked(|r| r.as_ref().map(|r| r.name.to_lowercase())).unwrap_or_default());
    let repo = format!("{}/{}", app().repo_owner, app().repo_name);
    let dismiss = move |_| {
        request.set(None);
        on_request_done.run(());
    };
    view! {
            {move || request.get().map(|r| view! {
                <section class="card request-panel">
                    <h3>"Anfrage von «" {r.name} "»"</h3>
                    {(!r.message.is_empty()).then(|| view! { <p class="request-panel__message">{r.message}</p> })}
                    <p class="muted">"Erstelle unten einen Zugangslink und schick ihn der Person zurück."</p>
                    <button type="button" class="button button--ghost" on:click=dismiss>"Anfrage schliessen"</button>
                </section>
            })}
            <AccessLinkForm base=app_url() repo share_title=format!("Zugang zu {}", app().title) token person />
            <SpaceOverview app=app() token />
    }
}
