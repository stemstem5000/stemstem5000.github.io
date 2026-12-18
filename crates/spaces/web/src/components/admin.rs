//! The admin area (#admin): hand out access. A person gets a token for the
//! data repository as an access link; with it, they create their own spaces
//! in every app and invite others. Nothing entered here is stored.
//!
//! It also lists the app's spaces in the repository with their names (kept in
//! plain text in each file) and when each was last changed, to tell spaces in
//! use from forgotten ones.

use leptos::prelude::*;
use leptos::task::spawn_local;
use spaces_core::links::{AccessGrant, MAX_PERSON_NAME, SpaceRequest, access_link};
use spaces_core::space::{list_spaces, listed_name, space_path};
use spaces_core::{DataStore, Error};
use wasm_bindgen::JsCast;

use crate::browser::{app_url, can_share, confirm, copy_to_clipboard, format_date_time, share};
use crate::config::{SpaceApp, app};
use crate::device::{known_spaces, load_access_of};
use crate::store::open_data_store_of;

fn select_on_focus(ev: leptos::ev::FocusEvent) {
    if let Some(t) = ev.target().and_then(|t| t.dyn_into::<web_sys::HtmlTextAreaElement>().ok()) {
        t.select();
    }
}

#[component]
fn CopyField(label: &'static str, #[prop(into)] value: Signal<String>) -> impl IntoView {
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
        spawn_local(async move {
            let _ = share(&format!("Zugang zu {}", app().title), None, &url).await;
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
            "«{name}» aus dem Repository löschen? Wer dabei ist, sieht danach, dass die Datei fehlt, und kann sie mit der Passphrase aus dem Verlauf zurückholen."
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
        </section>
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
    let token = RwSignal::new(String::new());
    // Whom the link is for: their requests name them.
    let person = RwSignal::new(request.as_ref().map(|r| r.name.clone()).unwrap_or_default());
    let expires = RwSignal::new(String::new());
    let request = RwSignal::new(request);
    let link = Signal::derive(move || {
        let grant = AccessGrant {
            token: token.get(),
            expires: Some(expires.get()).filter(|e| !e.is_empty()),
            name: Some(person.get()).filter(|n| !n.trim().is_empty()),
        };
        access_link(&grant, &app_url())
    });
    let has_token = move || !token.with(|t| t.trim().is_empty());
    let repo = format!("{}/{}", app().repo_owner, app().repo_name);
    let dismiss = move |_| {
        request.set(None);
        on_request_done.run(());
    };

    view! {
        <main class="app app--narrow">
            <header class="header">
                <div class="header__title">
                    <button type="button" class="button button--ghost" on:click=move |_| on_back.run(())>"← Zurück"</button>
                    <h1>"Admin"</h1>
                </div>
            </header>
            {move || request.get().map(|r| view! {
                <section class="card request-panel">
                    <h3>"Anfrage von «" {r.name} "»"</h3>
                    {(!r.message.is_empty()).then(|| view! { <p class="request-panel__message">{r.message}</p> })}
                    <p class="muted">"Erstelle unten einen Zugangslink und schick ihn der Person zurück."</p>
                    <button type="button" class="button button--ghost" on:click=dismiss>"Anfrage schliessen"</button>
                </section>
            })}
            <section class="card stack">
                <h2>"Zugang erteilen"</h2>
                <p class="muted">
                    "Ein Zugangslink gilt für alle Apps (Budget, Mahlzeitenplan, …). Damit legt die Person eigene "
                    "Bereiche an und lädt andere dazu ein. Lesen kann sie nur Bereiche, deren Passphrase sie kennt."
                </p>
                <ol class="steps">
                    <li>
                        <a href="https://github.com/settings/personal-access-tokens/new" target="_blank" rel="noopener noreferrer">
                            "Token auf GitHub erstellen"
                        </a>
                        ": Fine-grained, nur Repository " <code>{repo.clone()}</code>
                        ", Berechtigung «Contents: Read and write». Ein Token pro Person."
                    </li>
                    <li>"Token, Ablaufdatum und Name hier eintragen und den Link der Person schicken."</li>
                </ol>
                <label class="field">
                    <span class="field__label">"Token für " {repo}</span>
                    <input type="password" autocomplete="off" spellcheck="false"
                        placeholder=if cfg!(debug_assertions) { "Entwicklung: dev" } else { "github_pat_…" }
                        prop:value=move || token.get() on:input=move |ev| token.set(event_target_value(&ev)) />
                </label>
                <label class="field">
                    <span class="field__label">"Läuft ab am (wie auf GitHub gewählt)"</span>
                    <input type="date" prop:value=move || expires.get() on:input=move |ev| expires.set(event_target_value(&ev)) />
                    <span class="field__hint">"Die App erinnert die Person einen Monat vorher, um einen neuen Link zu bitten."</span>
                </label>
                <label class="field">
                    <span class="field__label">"Name der Person"</span>
                    <input autocomplete="off" maxlength=MAX_PERSON_NAME.to_string() placeholder="z. B. Anna"
                        prop:value=move || person.get() on:input=move |ev| person.set(event_target_value(&ev)) />
                    <span class="field__hint">"Steht bei jeder Änderung im Verlauf, so siehst du hier, wer zuletzt etwas gemacht hat. Die Person kann ihn unter «Mehr» ändern."</span>
                </label>
                <Show when=has_token>
                    <CopyField label="Zugangslink" value=link />
                    <p class="muted">
                        "Der Link enthält den Token: nur direkt an die Person schicken (z. B. Signal), nicht in Gruppen oder "
                        "öffentlich. Zugang entziehen: den Token auf GitHub löschen."
                    </p>
                </Show>
            </section>
            <SpaceOverview app=app() token />
        </main>
    }
}
