//! Home screen in the browser: a Leptos view of the apps in `hub-core`, at
//! `#einstellungen` the settings of the account (recovery key, password,
//! username), and at `#admin` personal access links, the accounts and the
//! spaces of every app.
//! A personal access link (`#access=…`) opened here is kept for every app.

use hub_core::{APPS, FOOTER, INSTALL, INSTALL_INTRO, INSTALL_NOTE, INSTALL_TITLE};
use leptos::prelude::*;
use spaces_core::links::parse_access;
use spaces_web::SpaceApp;
use spaces_web::account::signed_in_user;
use spaces_web::browser::{app_url, location_hash, replace_url, window};
use spaces_web::components::admin::{AccessLinkForm, AccountOverview, AdminGate, SpaceOverview};
use spaces_web::components::settings::AccountSettings;
use spaces_web::components::start::{gear_icon, mark_hub_shown};
use spaces_web::device::store_grant;

/// The apps with shared spaces. The first one (Budget) also opens the admin area, so it stays first.
const SPACE_APPS: [&SpaceApp; 4] =
    [&budget_core::SPACE_APP, &finanzapp_core::SPACE_APP, &mahlzeiten_core::SPACE_APP, &backen_core::SPACE_APP];

fn main() {
    console_error_panic_hook::set_once();
    // «← Alle Apps» in the apps goes back here instead of opening the hub anew.
    mark_hub_shown();
    mount_to_body(Root);
}

/// Which page the address shows.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Page {
    Home,
    Settings,
    Admin,
}

fn page() -> Page {
    match location_hash().as_str() {
        "#admin" => Page::Admin,
        "#einstellungen" => Page::Settings,
        _ => Page::Home,
    }
}

/// Keeps a personal access link from the address bar (and removes the token from it).
fn take_access() -> bool {
    let Some(grant) = parse_access(&location_hash()) else { return false };
    store_grant(&grant);
    replace_url(&window().location().pathname().unwrap_or_default());
    true
}

#[component]
fn Root() -> impl IntoView {
    let current = RwSignal::new(page());
    let welcomed = RwSignal::new(take_access());
    let listener = window_event_listener_untyped("hashchange", move |_| {
        if take_access() {
            welcomed.set(true);
        }
        current.set(page());
    });
    on_cleanup(move || listener.remove());
    let leave = move || {
        replace_url(&window().location().pathname().unwrap_or_default());
        current.set(Page::Home);
    };
    move || match current.get() {
        Page::Admin => view! { <Admin on_back=leave /> }.into_any(),
        Page::Settings => view! { <Settings on_back=leave /> }.into_any(),
        Page::Home => view! { <Home welcomed /> }.into_any(),
    }
}

/// The account's settings.
#[component]
fn Settings(#[prop(into)] on_back: Callback<()>) -> impl IntoView {
    let back = move |_| on_back.run(());
    view! {
        <main class="screen admin settings">
            <header class="admin__header">
                <button type="button" class="button button--ghost" on:click=back>"← Zurück"</button>
                <h1>"Einstellungen"</h1>
            </header>
            <AccountSettings app=SPACE_APPS[0] />
        </main>
    }
}

/// Personal access links, the accounts, and all spaces of all apps in the data
/// repository with their names and when each was last changed.
#[component]
fn Admin(#[prop(into)] on_back: Callback<()>) -> impl IntoView {
    let back = move |_| on_back.run(());
    view! {
        <main class="screen admin">
            <header class="admin__header">
                <button type="button" class="button button--ghost" on:click=back>"← Zurück"</button>
                <h1>"Admin"</h1>
            </header>
            <AdminGate app=SPACE_APPS[0]>
                <AdminContent />
            </AdminGate>
        </main>
    }
}

#[component]
fn AdminContent() -> impl IntoView {
    let token = RwSignal::new(String::new());
    let person = RwSignal::new(String::new());
    let refresh = RwSignal::new(0u32);
    let first = SPACE_APPS[0];
    let repo = format!("{}/{}", first.repo_owner, first.repo_name);
    // The link opens the home screen; from there every app signs in with it.
    let base = app_url();
    view! {
            <AccessLinkForm base repo share_title="Zugang zu den Apps" token person />
            <section class="card stack">
                <h2>"Übersicht"</h2>
                <p class="muted">
                    "Die Konten und alle Bereiche aller Apps im Daten-Repository, mit Namen und letzter Änderung. "
                    "«Name noch unbekannt» heisst: seit der Umstellung noch nie geöffnet. Lange Unverändertes ist meist "
                    "ein vergessener Versuch. Wer dabei ist, kann einen Bereich auch selbst unter «Mehr» löschen."
                </p>
                <label class="field">
                    <span class="field__label">"Token (leer: der oben oder der Zugang dieses Geräts)"</span>
                    <input type="password" autocomplete="off" spellcheck="false"
                        placeholder=if cfg!(debug_assertions) { "Entwicklung: dev" } else { "github_pat_…" }
                        prop:value=move || token.get() on:input=move |ev| token.set(event_target_value(&ev)) />
                </label>
                <div class="button-row">
                    <button type="button" class="button" on:click=move |_| refresh.update(|n| *n += 1)>"Alle anzeigen"</button>
                </div>
            </section>
            <AccountOverview app=first token refresh />
            {SPACE_APPS
                .into_iter()
                .map(|app| {
                    let heading = format!("{} · {}", app.title, app.words.spaces);
                    view! { <SpaceOverview app token heading refresh /> }
                })
                .collect_view()}
    }
}

#[component]
fn Home(welcomed: RwSignal<bool>) -> impl IntoView {
    let user = signed_in_user();
    view! {
        <main class="screen">
            {user.map(|user| view! {
                <header class="topbar">
                    <p class="topbar__user">"Angemeldet als " <strong>{user}</strong></p>
                    <a class="topbar__settings" href="#einstellungen" aria-label="Einstellungen" title="Einstellungen">
                        {gear_icon()}
                    </a>
                </header>
            })}
            <Show when=move || welcomed.get()>
                <p class="welcome" role="status">
                    "Dein Zugang ist gespeichert. Öffne eine App, um dein Konto anzulegen oder dich anzumelden; "
                    "danach gilt es für alle Apps."
                </p>
            </Show>
            <nav class="apps" aria-label="Applikationen">
                {APPS
                    .iter()
                    .map(|app| {
                        view! {
                            <a class="app" href=app.href>
                                <img class="app-icon" src=app.icon alt="" width="96" height="96" />
                                <span class="app-name">{app.name}</span>
                                <span class="app-hint">{app.hint}</span>
                            </a>
                        }
                    })
                    .collect_view()}
            </nav>
            <details class="install">
                <summary>{INSTALL_TITLE}</summary>
                <p class="install__intro">{INSTALL_INTRO}</p>
                <div class="install__guides">
                    {INSTALL
                        .iter()
                        .map(|guide| {
                            view! {
                                <section>
                                    <h2>{guide.platform}</h2>
                                    <ol>{guide.steps.iter().map(|step| view! { <li>{*step}</li> }).collect_view()}</ol>
                                </section>
                            }
                        })
                        .collect_view()}
                </div>
                <p class="install__note">{INSTALL_NOTE}</p>
            </details>
            <footer class="dock">
                <div class="dock__note">
                    {FOOTER
                        .iter()
                        .map(|(lead, text)| view! { <p><strong>{*lead}</strong> " " {*text}</p> })
                        .collect_view()}
                </div>
            </footer>
        </main>
    }
}
