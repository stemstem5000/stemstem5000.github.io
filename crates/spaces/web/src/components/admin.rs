//! The parts of the admin area (`#admin` in the hub): hand out access, the
//! accounts, and the spaces of every app. Each person gets their own token for
//! the data repository as a personal access link; with it, they create their
//! account and then their own spaces in every app. Nothing entered here is stored.
//!
//! The lists read the repository with this device's access. The names of spaces
//! are encrypted: the admin sees only those of the spaces in their own account,
//! of the others the id, and when and by which account they were last saved.

use spaces_core::lang::tr;
use spaces_core::trf;
use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;

use futures_util::future::try_join;
use futures_util::lock::Mutex;
use leptos::prelude::*;
use leptos::task::spawn_local;
use spaces_core::account::{ACCOUNTS_DIR, AccountFile, account_path, list_accounts, parse_account_file};
use spaces_core::invites::forget_person;
use spaces_core::links::{AccessGrant, Commit, MAX_PERSON_NAME, access_link};
use spaces_core::plain_name::{has_plain_name, only_removed_name, remove_plain_name};
use spaces_core::restore::{Removed, find_removed, restore_removed};
use spaces_core::space::{SPACES_DIR, list_spaces, space_path};
use spaces_core::store::read_all;
use spaces_core::usage::{RECOMMENDED_MAX, format_share, format_size};
use spaces_core::{DataStore, Error};
use wasm_bindgen::JsCast;

use crate::account::{AdminCheck, check_admin, current_in};
use crate::browser::{can_share, confirm, copy_to_clipboard, format_date_time, share};
use crate::config::SpaceApp;
use crate::device::{known_spaces, load_access_of};
use crate::store::{Store, open_account_store, open_data_store_of};

/// This device's access, which the lists read the repository with.
fn access(app: &SpaceApp) -> Result<String, Error> {
    load_access_of(app).ok_or(Error::Access)
}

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
                {move || if copied.get() { tr("Kopiert ✓", "Copied ✓") } else { tr("Kopieren", "Copy") }}
            </button>
            {can_share().then(|| view! { <button type="button" class="button button--ghost" on:click=send>{tr("Teilen …", "Share …")}</button> })}
        </div>
    }
}

/// What a list shows: what is there, or what was deleted. Reloaded whenever
/// `refresh` changes.
#[derive(Clone, Copy)]
pub struct Shown {
    pub removed: RwSignal<bool>,
    pub refresh: RwSignal<u32>,
}

impl Shown {
    pub fn new() -> Self {
        Self { removed: RwSignal::new(false), refresh: RwSignal::new(0) }
    }
}

impl Default for Shown {
    fn default() -> Self {
        Self::new()
    }
}

/// Switches between what is there and what was deleted, and loads again.
#[component]
pub fn ShownBar(shown: Shown) -> impl IntoView {
    view! {
        <div class="button-row admin__tools">
            <button type="button" class="button button--ghost" on:click=move |_| shown.removed.update(|r| *r = !*r)>
                {move || if shown.removed.get() { tr("← Vorhandene anzeigen", "← Show existing") } else { tr("Gelöschte anzeigen", "Show deleted") }}
            </button>
            <button type="button" class="button button--ghost" on:click=move |_| shown.refresh.update(|n| *n += 1)>
                {tr("Neu laden", "Reload")}
            </button>
        </div>
    }
}

/// «Konten · 4», or «Konten · gelöscht».
fn heading(shown: Shown, title: &'static str, count: impl Fn() -> Option<usize> + Send + 'static) -> impl IntoView {
    let detail = move || {
        if shown.removed.get() { Some(tr("gelöscht", "deleted").to_owned()) } else { count().map(|n| n.to_string()) }
    };
    view! { <h2>{title} {move || detail().map(|d| view! { <span class="muted">" · " {d}</span> })}</h2> }
}

/// A space in the repository, as far as the admin can see it.
#[derive(Clone, Debug, PartialEq)]
struct Listed {
    id: String,
    /// When its file last changed, ISO 8601; empty if unknown.
    changed: String,
    /// Who changed it last, as their device names them; empty if unknown.
    changed_by: String,
    /// Its name, if it is one of the admin's own spaces.
    name: Option<String>,
}

/// The names of the admin's own spaces in `app`, by id: from their account, newer ones from this device.
async fn own_names(app: &'static SpaceApp) -> HashMap<String, String> {
    let account = current_in(app).await.ok().flatten();
    let entries = account.map(|a| a.keyring.spaces).unwrap_or_default();
    let mut names: HashMap<String, String> =
        entries.into_iter().filter(|e| e.app == app.data_dir).map(|e| (e.id, e.name)).collect();
    names.extend(known_spaces(app).spaces.into_iter().filter(|k| !k.label.is_empty()).map(|k| (k.id, k.label)));
    names.retain(|_, name| !name.is_empty());
    names
}

/// When and by whom the space was last saved: taking out its plain name was no save.
async fn last_save(store: &Store, path: &str) -> Result<Commit, Error> {
    let last = store.last_change(path).await?.unwrap_or_default();
    if !only_removed_name(&last.title) {
        return Ok(last);
    }
    Ok(store.history(path, 1).await?.into_iter().find(|c| !only_removed_name(&c.title)).unwrap_or(last))
}

thread_local! {
    /// GitHub refuses commits at the same time, and the lists of all apps load at once.
    static CLEANING: Rc<Mutex<()>> = Rc::default();
}

/// Takes the names in plain text out of older files. Best effort: what does
/// not work now is tried again with the next visit.
async fn remove_plain_names(app: &'static SpaceApp, ids: Vec<String>) {
    let Ok(token) = access(app) else { return };
    let store = open_data_store_of(app, &token);
    let cleaning = CLEANING.with(Rc::clone);
    let _one_at_a_time = cleaning.lock().await;
    for id in ids {
        let Ok(Some(file)) = store.read(&space_path(&id)).await else { continue };
        let _ = remove_plain_name(&*store, &id, &file).await;
    }
}

async fn list_all(app: &'static SpaceApp) -> Result<Vec<Listed>, Error> {
    let store = open_data_store_of(app, &access(app)?);
    let names = own_names(app).await;
    let plain = RefCell::new(Vec::new());
    let (store, names, plain_ids) = (&*store, &names, &plain);
    let mut listed = read_all(list_spaces(store).await?, |id| async move {
        let path = space_path(&id);
        let (last, file) = try_join(last_save(store, &path), store.read(&path)).await?;
        if file.is_some_and(|f| has_plain_name(&f.text)) {
            plain_ids.borrow_mut().push(id.clone());
        }
        let name = names.get(&id).cloned();
        Ok(Listed { id, changed: last.date, changed_by: last.author, name })
    })
    .await?;
    // Newest first; ISO dates sort as text.
    listed.sort_by(|a, b| b.changed.cmp(&a.changed));
    let plain = plain.into_inner();
    if !plain.is_empty() {
        spawn_local(remove_plain_names(app, plain));
    }
    Ok(listed)
}

/// Removes the file. Its people see that it is gone and can bring it back from the history.
async fn remove_space(app: &'static SpaceApp, id: &str) -> Result<(), Error> {
    let store = open_data_store_of(app, &access(app)?);
    let path = space_path(id);
    let Some(file) = store.read(&path).await? else { return Ok(()) };
    store.remove(&path, &file.sha, &format!("Bereich {id} vom Admin gelöscht")).await
}

/// The name of an own space, else «Bereich 0123456789abcdef».
fn space_label(name: Option<String>, id: &str) -> String {
    name.unwrap_or_else(|| trf!("Bereich {id}", "Space {id}"))
}

/// «25.12.2026, 10:00, von anna», as far as it is known.
fn when_and_who(date: &str, author: &str) -> String {
    let when = if date.is_empty() { tr("unbekannt", "unknown").to_owned() } else { format_date_time(date) };
    if author.is_empty() { when } else { trf!("{when}, von {author}", "{when}, by {author}") }
}

/// The spaces of `app` in the repository, for cleaning up.
#[component]
pub fn SpaceOverview(app: &'static SpaceApp, shown: Shown) -> impl IntoView {
    let spaces = RwSignal::new(None::<Vec<Listed>>);
    let error = RwSignal::new(None::<String>);
    let load = move || {
        spaces.set(None);
        error.set(None);
        spawn_local(async move {
            match list_all(app).await {
                Ok(list) => {
                    spaces.try_set(Some(list));
                }
                Err(e) => {
                    error.try_set(Some(e.to_string()));
                }
            }
        });
    };
    Effect::new(move |_| {
        shown.refresh.track();
        load();
    });
    let delete = move |entry: Listed| {
        let name = space_label(entry.name.clone(), &entry.id);
        if !confirm(&trf!(
            "«{name}» löschen? Wer dabei ist, sieht danach, dass die Datei fehlt, und kann sie aus dem Verlauf zurückholen.",
            "Delete “{name}”? The members will then see that the file is missing and can restore it from the history."
        )) {
            return;
        }
        spawn_local(async move {
            match remove_space(app, &entry.id).await {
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
    let row = move |entry: Listed| {
        let detail = when_and_who(&entry.changed, &entry.changed_by);
        let label = space_label(entry.name.clone(), &entry.id);
        view! {
            <li class="space-overview__item">
                <div>
                    <strong>{label}</strong>
                    <div class="muted">{detail}</div>
                </div>
                <button type="button" class="button button--ghost button--danger"
                    on:click=move |_| delete(entry.clone())>{tr("Löschen", "Delete")}</button>
            </li>
        }
    };
    let count = move || spaces.with(|l| l.as_ref().map(Vec::len));
    view! {
        <section class="card stack">
            {heading(shown, app.title(), count)}
            {move || error.get().map(|e| view! { <p class="banner banner--error" role="alert">{e}</p> })}
            {move || if shown.removed.get() {
                view! { <RemovedOverview app kind=RemovedKind::Spaces shown on_restored=move |()| load() /> }.into_any()
            } else {
                match spaces.get() {
                    None if error.with(Option::is_some) => ().into_any(),
                    None => view! { <p class="muted">{tr("Lade …", "Loading …")}</p> }.into_any(),
                    // The heading says «0».
                    Some(list) if list.is_empty() => ().into_any(),
                    Some(list) => {
                        view! { <ul class="space-overview">{list.into_iter().map(row).collect_view()}</ul> }.into_any()
                    }
                }
            }}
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
    fn label(self, removed: &Removed, names: &HashMap<String, String>) -> Option<String> {
        let stem = removed.name.strip_suffix(".json").filter(|s| !s.is_empty() && !s.contains('.'))?;
        Some(match self {
            Self::Spaces => space_label(names.get(stem).cloned(), stem),
            Self::Accounts => stem.to_owned(),
        })
    }
}

/// Removed spaces or accounts, to bring back. Shown only when asked: on
/// GitHub it reads the folder's history.
#[component]
fn RemovedOverview(
    app: &'static SpaceApp,
    kind: RemovedKind,
    shown: Shown,
    /// Called after something came back, to reload the list of what is there.
    #[prop(into)]
    on_restored: Callback<()>,
) -> impl IntoView {
    let removed = RwSignal::new(None::<Vec<(String, Removed)>>);
    let error = RwSignal::new(None::<String>);
    Effect::new(move |_| {
        shown.refresh.track();
        removed.set(None);
        error.set(None);
        spawn_local(async move {
            let found = async { find_removed(&*kind.store(app, &access(app)?), kind.dir()).await }.await;
            match found {
                Ok(list) => {
                    let names = own_names(app).await;
                    let labelled = list.into_iter().filter_map(|r| kind.label(&r, &names).map(|l| (l, r))).collect();
                    removed.try_set(Some(labelled));
                }
                Err(e) => {
                    error.try_set(Some(e.to_string()));
                }
            }
        });
    });
    let restore = move |label: String, entry: Removed| {
        if !confirm(&trf!(
            "«{label}» wiederherstellen, wie es vor dem Löschen war?",
            "Restore “{label}” as it was before it was deleted?"
        )) {
            return;
        }
        spawn_local(async move {
            let restored = async { restore_removed(&*kind.store(app, &access(app)?), &entry).await }.await;
            match restored {
                Ok(()) => {
                    removed.try_update(|l| {
                        if let Some(l) = l {
                            l.retain(|(_, r)| r.name != entry.name);
                        }
                    });
                    on_restored.run(());
                }
                Err(Error::Conflict) => {
                    error.try_set(Some(trf!("«{label}» gibt es inzwischen wieder.", "“{label}” exists again by now.")));
                }
                Err(e) => {
                    error.try_set(Some(e.to_string()));
                }
            }
        });
    };
    let row = move |(label, entry): (String, Removed)| {
        let name = label.clone();
        view! {
            <li class="space-overview__item">
                <div>
                    <strong>{name}</strong>
                    <div class="muted">{tr("Gelöscht ", "Deleted ")} {when_and_who(&entry.removed.date, &entry.removed.author)}</div>
                </div>
                <button type="button" class="button button--ghost"
                    on:click=move |_| restore(label.clone(), entry.clone())>{tr("Wiederherstellen", "Restore")}</button>
            </li>
        }
    };
    view! {
        {move || error.get().map(|e| view! { <p class="banner banner--error" role="alert">{e}</p> })}
        {move || match removed.get() {
            None if error.with(Option::is_some) => ().into_any(),
            None => view! { <p class="muted">{tr("Suche im Verlauf …", "Searching the history …")}</p> }.into_any(),
            Some(list) if list.is_empty() => view! { <p class="muted">{tr("Nichts Gelöschtes gefunden.", "Nothing deleted found.")}</p> }.into_any(),
            Some(list) => {
                view! { <ul class="space-overview">{list.into_iter().map(row).collect_view()}</ul> }.into_any()
            }
        }}
    }
}

/// GitHub allows no longer names for tokens.
const MAX_TOKEN_NAME: usize = 40;

/// A personal access link: the person's own token and a suggestion for their
/// username. The tokens do not expire, so the link names no day.
#[component]
pub fn AccessLinkForm(
    /// Address the link opens: the home screen.
    base: String,
    /// The app whose data repository it is for.
    app: &'static SpaceApp,
    person: RwSignal<String>,
) -> impl IntoView {
    let token = RwSignal::new(String::new());
    let link = Signal::derive(move || {
        let grant = AccessGrant {
            token: token.get(),
            expires: None,
            name: Some(person.get()).filter(|n| !n.trim().is_empty()),
        };
        access_link(&grant, &base)
    });
    // GitHub fills in its form from the address; it has no parameter for the
    // repository, so that step stands out below.
    let create = move || {
        let name: String = person.with(|p| p.trim().chars().take(MAX_TOKEN_NAME).collect());
        let encode = |text: &str| String::from(js_sys::encode_uri_component(text));
        let mut url = format!(
            "https://github.com/settings/personal-access-tokens/new?target_name={}&expires_in=none&contents=write",
            app.repo_owner
        );
        if !name.is_empty() {
            url += &format!(
                "&name={}&description={}",
                encode(&name),
                encode(&trf!("Zugang zu den Apps für {name}", "Access to the apps for {name}"))
            );
        }
        url
    };
    view! {
        <section class="card stack">
            <h2>{tr("Zugangslink erstellen", "Create access link")}</h2>
            <p class="muted">
                {tr("Jede Person bekommt einen eigenen Token. Mit dem Link legt sie einmal ihr Konto an, danach meldet sie ", "Every person gets their own token. With the link they create their account once; after that they sign in ")}
                {tr("sich mit dem Passkey an.", "with the passkey.")}
            </p>
            <label class="field">
                <span class="field__label">{tr("1. Name der Person", "1. Name of the person")}</span>
                <input autocomplete="off" maxlength=MAX_PERSON_NAME.to_string() placeholder=tr("z. B. anna", "e.g. anna")
                    prop:value=move || person.get() on:input=move |ev| person.set(event_target_value(&ev)) />
                <span class="field__hint">
                    {tr("Wird zum Namen des Tokens und zum Vorschlag für den Benutzernamen, sie kann einen anderen wählen.", "Becomes the name of the token and the suggested username; they can choose another one.")}
                </span>
            </label>
            <div class="field">
                <span class="field__label">{tr("2. Token auf GitHub", "2. Token on GitHub")}</span>
                <div>
                    <a class="button" href=create target="_blank" rel="noopener noreferrer">{tr("Token auf GitHub erstellen", "Create token on GitHub")}</a>
                </div>
                <span>
                    <strong>
                        {tr("Dort unter «Repository access» «Only select repositories» und nur ", "There, under “Repository access”, choose “Only select repositories” and only ")} <code>{app.repo_name}</code>
                        {tr(" wählen.", ".")}
                    </strong>
                    {tr(" GitHub kann das nicht vorausfüllen. Ohne diesen Schritt könnte die Person in allen deinen ", " GitHub cannot fill this in for you. Without this step the person could write to all of your ")}
                    {tr("Repositories schreiben.", "repositories.")}
                </span>
                <span class="field__hint">
                    {tr("Vorausgefüllt sind Name, «No expiration» und «Contents: Read and write».", "Name, “No expiration” and “Contents: Read and write” are already filled in.")}
                </span>
            </div>
            <label class="field">
                <span class="field__label">{tr("3. Token hier einfügen", "3. Paste the token here")}</span>
                <input type="password" autocomplete="off" spellcheck="false"
                    placeholder=if cfg!(debug_assertions) { tr("Entwicklung: dev", "Development: dev") } else { "github_pat_…" }
                    prop:value=move || token.get() on:input=move |ev| token.set(event_target_value(&ev)) />
            </label>
            <Show when=move || token.with(|t| !t.trim().is_empty())>
                <CopyField label=tr("4. Zugangslink, direkt an die Person schicken", "4. Access link, send it directly to the person") value=link share_title=tr("Zugang zu den Apps", "Access to the apps").to_owned() />
                <p class="muted">
                    {tr("Der Link enthält den Token: nicht in Gruppen oder öffentlich teilen. Er gilt, bis du den Token auf ", "The link contains the token: do not share it in groups or publicly. It is valid until you delete the token on ")}
                    {tr("GitHub löschst.", "GitHub.")}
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
        let passkeys = |count| {
            if count == 1 {
                tr("1 Passkey", "1 passkey").to_owned()
            } else {
                trf!("{count} Passkeys", "{count} passkeys")
            }
        };
        match self {
            Self::Unreadable => tr("Datei nicht lesbar", "File not readable").into(),
            Self::NoLogin => tr("Anmeldung noch nicht eingerichtet", "Sign-in not set up yet").into(),
            Self::PasswordOnly => tr("Nur Passwort", "Password only").into(),
            Self::Both(count) => trf!("Passwort und {}", "Password and {}", passkeys(count)),
            Self::PasskeysOnly(count) => passkeys(count),
        }
    }
}

/// An account in the repository: who, when it last changed, and how it signs in.
#[derive(Clone, Debug, PartialEq)]
struct ListedAccount {
    username: String,
    changed: String,
    stage: Stage,
}

async fn list_all_accounts(app: &'static SpaceApp) -> Result<Vec<ListedAccount>, Error> {
    let store = open_account_store(app, &access(app)?);
    let store = &*store;
    let mut listed = read_all(list_accounts(store).await?, |username| async move {
        let path = account_path(&username);
        let (last, file) = try_join(store.last_change(&path), store.read(&path)).await?;
        let file = file.and_then(|file| parse_account_file(&file.text, &username).ok());
        let stage = file.as_ref().map_or(Stage::Unreadable, Stage::of);
        Ok(ListedAccount { username, changed: last.unwrap_or_default().date, stage })
    })
    .await?;
    // Those still to switch first.
    listed.sort_by_key(|a| a.stage);
    Ok(listed)
}

async fn remove_account(app: &'static SpaceApp, username: &str) -> Result<(), Error> {
    let store = open_account_store(app, &access(app)?);
    let path = account_path(username);
    if let Some(file) = store.read(&path).await? {
        store.remove(&path, &file.sha, &format!("Konto {username} vom Admin gelöscht")).await?;
    }
    let _ = forget_person(&*store, username).await;
    Ok(())
}

/// How much of the room on GitHub the data repository takes.
#[component]
pub fn StorageUsage(app: &'static SpaceApp, shown: Shown) -> impl IntoView {
    let used = RwSignal::new(None::<Result<f64, String>>);
    Effect::new(move |_| {
        shown.refresh.track();
        used.set(None);
        spawn_local(async move {
            let found = async { open_account_store(app, &access(app)?).used_bytes().await }.await;
            used.try_set(Some(found.map_err(|e| e.to_string())));
        });
    });
    view! {
        <section class="card stack">
            <h2>{tr("Speicher", "Storage")}</h2>
            {move || match used.get() {
                None => view! { <p class="muted">{tr("Lade …", "Loading …")}</p> }.into_any(),
                Some(Err(e)) => view! { <p class="banner banner--error" role="alert">{e}</p> }.into_any(),
                Some(Ok(bytes)) => {
                    let share = (bytes / RECOMMENDED_MAX * 100.0).min(100.0);
                    view! {
                        <p class="usage__text">
                            <strong>{format_size(bytes)}</strong> {tr(" von 10 GB belegt (", " of 10 GB used (")} {format_share(bytes)} ")"
                        </p>
                        <div class="usage" aria-hidden="true"><span style:width=format!("{share:.2}%")></span></div>
                        <p class="muted">
                            {tr("So gross ist ", "This is the size of ")} <code>{app.repo_name}</code> {tr(" samt Verlauf, darum wächst es mit jeder Speicherung. ", " including its history, so it grows with every save. ")}
                            {tr("GitHub empfiehlt höchstens 10 GB und zählt nicht sofort nach.", "GitHub recommends at most 10 GB and does not recount immediately.")}
                        </p>
                    }
                    .into_any()
                }
            }}
        </section>
    }
}

/// The accounts in the data repository. Deleting one takes away its keyring,
/// not its token (that is deleted on GitHub) and not its spaces.
#[component]
pub fn AccountOverview(app: &'static SpaceApp, shown: Shown) -> impl IntoView {
    let accounts = RwSignal::new(None::<Vec<ListedAccount>>);
    let error = RwSignal::new(None::<String>);
    let load = move || {
        accounts.set(None);
        error.set(None);
        spawn_local(async move {
            match list_all_accounts(app).await {
                Ok(list) => {
                    accounts.try_set(Some(list));
                }
                Err(e) => {
                    error.try_set(Some(e.to_string()));
                }
            }
        });
    };
    Effect::new(move |_| {
        shown.refresh.track();
        load();
    });
    let delete = move |username: String| {
        if !confirm(&trf!(
            "Konto «{username}» löschen? Die Person verliert ihren Schlüsselbund: Bereiche, die sie mit niemandem teilt, \
             kann danach niemand mehr öffnen. Kommt sie nur nicht mehr hinein, legt sie mit ihrem \
             Wiederherstellungsschlüssel selbst einen neuen Passkey an. Den Token löschst du auf GitHub.",
            "Delete the account “{username}”? The person loses their key ring: spaces they share with nobody can then no longer be opened by anyone. If they just cannot get in, they can create a new passkey themselves with their recovery key. You delete the token on GitHub."
        )) {
            return;
        }
        spawn_local(async move {
            match remove_account(app, &username).await {
                Ok(()) => {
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
    let row = move |account: ListedAccount| {
        let detail =
            trf!("{} · geändert {}", "{} · changed {}", account.stage.text(), when_and_who(&account.changed, ""));
        let username = account.username.clone();
        view! {
            <li class="space-overview__item">
                <div>
                    <strong>{account.username}</strong>
                    <div class="muted">{detail}</div>
                </div>
                <button type="button" class="button button--ghost button--danger"
                    on:click=move |_| delete(username.clone())>{tr("Löschen", "Delete")}</button>
            </li>
        }
    };
    let count = move || accounts.with(|l| l.as_ref().map(Vec::len));
    view! {
        <section class="card stack">
            {heading(shown, tr("Konten", "Accounts"), count)}
            {move || error.get().map(|e| view! { <p class="banner banner--error" role="alert">{e}</p> })}
            {move || if shown.removed.get() {
                view! { <RemovedOverview app kind=RemovedKind::Accounts shown on_restored=move |()| load() /> }.into_any()
            } else {
                match accounts.get() {
                    None if error.with(Option::is_some) => ().into_any(),
                    None => view! { <p class="muted">{tr("Lade …", "Loading …")}</p> }.into_any(),
                    Some(list) if list.is_empty() => view! { <p class="muted">{tr("Noch keine.", "None yet.")}</p> }.into_any(),
                    Some(list) => {
                        let open = list.iter().filter(|a| !matches!(a.stage, Stage::PasskeysOnly(_))).count();
                        view! {
                            {(open > 0).then(|| view! {
                                <p class="muted">
                                    {trf!("{open} von {} noch nicht ganz auf Passkeys umgestellt. ", "{open} of {} not fully switched to passkeys yet. ", list.len())}
                                    {tr("Die App schlägt es ihnen von selbst vor.", "The app suggests it to them by itself.")}
                                </p>
                            })}
                            <ul class="space-overview">{list.into_iter().map(row).collect_view()}</ul>
                        }
                        .into_any()
                    }
                }
            }}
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
        None => view! { <p class="muted">{tr("Prüfe dein Konto …", "Checking your account …")}</p> }.into_any(),
        Some(Ok(AdminCheck::Admin(_))) => children().into_any(),
        Some(Ok(AdminCheck::NotAdmin(user))) => view! {
            <section class="card stack">
                <h2>{tr("Nur für Admins", "Admins only")}</h2>
                <p class="muted">{tr("Du bist als «", "You are signed in as “")} {user} {tr("» angemeldet. Dieser Bereich ist für die Person, die die Apps betreut.", "”. This area is for the person who looks after the apps.")}</p>
            </section>
        }
        .into_any(),
        Some(Ok(AdminCheck::NotSignedIn)) => view! {
            <section class="card stack">
                <h2>{tr("Nur für Admins", "Admins only")}</h2>
                <p class="muted">{tr("Melde dich mit einem Admin-Konto an und öffne diese Seite dann noch einmal.", "Sign in with an admin account and then open this page again.")}</p>
            </section>
        }
        .into_any(),
        Some(Err(error)) => view! {
            <section class="card stack">
                <h2>{tr("Konto nicht geprüft", "Account not checked")}</h2>
                <p class="banner banner--error" role="alert">{error}</p>
                <p class="muted">{tr("Ohne Verbindung lässt sich nicht prüfen, ob du Admin bist. Versuch es später noch einmal.", "Without a connection it is not possible to check whether you are an admin. Try again later.")}</p>
            </section>
        }
        .into_any(),
    }
    }
}
