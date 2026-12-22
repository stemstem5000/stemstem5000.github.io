//! Home screen in the browser: a Leptos view of the apps in `hub-core`, at
//! `#einstellungen` the settings of the account (recovery key, password,
//! username), and at `#admin` personal access links, the accounts and the
//! spaces of every app.
//! At `#feedback` people report bugs and wishes (see [`tickets`]).
//! At `#neuigkeiten` they read what is new (see [`news`]).
//! At `#info` is how to install the apps and where the data is (see [`info`]).
//! At `#anmelden` signing in (or creating the account) without opening an app,
//! or asking for access. Such a request is a link (`#request=…`) that opens the
//! admin page.
//! A personal access link (`#access=…`) opened here is kept for every app and
//! leads to signing in.

mod info;
mod news;
mod tickets;

use hub_core::APPS;
use leptos::prelude::*;
use spaces_core::links::{SpaceRequest, parse_access, parse_request};
use spaces_web::SpaceApp;
use spaces_web::account::{note_app, signed_in_user};
use spaces_web::state::fill_space_lists;
use spaces_web::browser::{app_url, location_hash, replace_url, scroll_to_top, window};
use spaces_web::components::admin::{AccessLinkForm, AccountOverview, AdminGate, SpaceOverview};
use spaces_web::components::settings::AccountSettings;
use spaces_web::components::start::{AccountForm, NameSignIn, RequestCard, gear_icon, mark_hub_shown};
use spaces_web::device::{load_own_access, store_grant};

/// The apps with shared spaces. The first one (Budget) also opens the admin area, so it stays first.
const SPACE_APPS: [&SpaceApp; 4] =
    [&budget_core::SPACE_APP, &finanzapp_core::SPACE_APP, &mahlzeiten_core::SPACE_APP, &backen_core::SPACE_APP];

fn main() {
    console_error_panic_hook::set_once();
    // «← Alle Apps» in the apps goes back here instead of opening the hub anew.
    mark_hub_shown();
    // Signing in here works like in Budget: same accounts, same data repository.
    spaces_web::configure(SPACE_APPS[0]);
    for app in SPACE_APPS {
        note_app(app);
    }
    mount_to_body(Root);
}

/// Which page the address shows.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Page {
    Home,
    SignIn,
    Settings,
    Admin,
    Tickets,
    News,
    Info,
}

fn page() -> Page {
    match location_hash().as_str() {
        "#admin" => Page::Admin,
        "#einstellungen" => Page::Settings,
        "#anmelden" => Page::SignIn,
        news::HASH => Page::News,
        info::HASH => Page::Info,
        hash if hash.starts_with(tickets::HASH) => Page::Tickets,
        hash if parse_request(hash).is_some() => Page::Admin,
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
    // The apps then list the account's spaces at once, also those added on another device.
    if signed_in_user().is_some() {
        leptos::task::spawn_local(fill_space_lists());
    }
    tickets::prepare_admin_key();
    // An access link just opened: straight on to signing in.
    let welcomed = RwSignal::new(take_access());
    // Someone's request for access, opened from its link.
    let request = RwSignal::new(parse_request(&location_hash()));
    let current = RwSignal::new(if welcomed.get_untracked() { Page::SignIn } else { page() });
    let listener = window_event_listener_untyped("hashchange", move |_| {
        request.set(parse_request(&location_hash()));
        if take_access() {
            welcomed.set(true);
            current.set(Page::SignIn);
        } else if current.get_untracked() != page() {
            // The tickets have pages of their own: moving between them keeps what is loaded.
            current.set(page());
            scroll_to_top();
        }
    });
    on_cleanup(move || listener.remove());
    let leave = move || {
        replace_url(&window().location().pathname().unwrap_or_default());
        request.set(None);
        current.set(Page::Home);
    };
    move || match current.get() {
        Page::Admin => view! { <Admin request on_back=leave /> }.into_any(),
        Page::Settings => view! { <Settings on_back=leave /> }.into_any(),
        Page::SignIn => view! { <SignIn welcomed on_back=leave /> }.into_any(),
        Page::Tickets => view! { <tickets::TicketsPage on_back=leave /> }.into_any(),
        Page::News => view! { <news::NewsPage on_back=leave /> }.into_any(),
        Page::Info => view! { <info::InfoPage on_back=leave /> }.into_any(),
        Page::Home => view! { <Home /> }.into_any(),
    }
}

/// Signing in (or creating the account) with this device's access link; without
/// one, pasting it first.
#[component]
fn SignIn(welcomed: RwSignal<bool>, #[prop(into)] on_back: Callback<()>) -> impl IntoView {
    let back = move |_| on_back.run(());
    let has_access = RwSignal::new(load_own_access().is_some());
    let pasted = RwSignal::new(String::new());
    let bad = RwSignal::new(false);
    let paste = move |ev: leptos::ev::SubmitEvent| {
        ev.prevent_default();
        match parse_access(pasted.get_untracked().trim()) {
            Some(grant) => {
                store_grant(&grant);
                pasted.set(String::new());
                bad.set(false);
                welcomed.set(true);
                has_access.set(true);
            }
            None => bad.set(true),
        }
    };
    let done = Callback::new(|_user: String| {
        leptos::task::spawn_local(async {
            fill_space_lists().await;
            let _ = window().location().assign("/");
        });
    });
    view! {
        <main class="screen admin settings">
            <header class="admin__header">
                <button type="button" class="button button--ghost" on:click=back>"← Zurück"</button>
                <h1>"Anmelden"</h1>
            </header>
            {move || {
                if signed_in_user().is_some() {
                    view! {
                        <p class="banner">"Du bist schon angemeldet als " <strong>{signed_in_user()}</strong> "."</p>
                    }
                    .into_any()
                } else if has_access.get() {
                    view! {
                        <Show when=move || welcomed.get()>
                            <p class="banner" role="status">"Dein Zugang ist gespeichert, für alle Apps."</p>
                        </Show>
                        <AccountForm on_signed_in=done />
                    }
                    .into_any()
                } else {
                    view! {
                        <NameSignIn on_signed_in=done />
                        <form class="card stack" on:submit=paste>
                            <h2>"Zugangslink einfügen"</h2>
                            <p class="muted">
                                "Beim ersten Mal brauchst du deinen persönlichen Zugangslink, den du vom Admin bekommen "
                                "hast: Öffne ihn auf diesem Gerät oder füge ihn hier ein, dann legst du dein Konto an. "
                                "Auch mit einem neuen Link, weil der alte abgelaufen ist, geht es hier weiter."
                            </p>
                            <label class="field" class:field--invalid=move || bad.get()>
                                <span class="field__label">"Zugangslink"</span>
                                <input
                                    type="text"
                                    autocomplete="off"
                                    spellcheck="false"
                                    prop:value=move || pasted.get()
                                    on:input=move |ev| {
                                        pasted.set(event_target_value(&ev));
                                        bad.set(false);
                                    }
                                />
                                <Show when=move || bad.get()>
                                    <span class="field__error">"Das ist kein Zugangslink."</span>
                                </Show>
                            </label>
                            <div>
                                <button type="submit" class="button" disabled=move || pasted.with(|p| p.trim().is_empty())>
                                    "Weiter"
                                </button>
                            </div>
                        </form>
                        // For those who have no link yet.
                        <RequestCard subject="alle Apps" />
                    }
                    .into_any()
                }
            }}
        </main>
    }
}

/// The account's settings; for admins also the way to the admin area.
#[component]
fn Settings(#[prop(into)] on_back: Callback<()>) -> impl IntoView {
    let back = move |_| on_back.run(());
    // Only the way there: the admin area checks the account itself.
    let admin = move || signed_in_user().is_some_and(|user| spaces_core::account::is_admin(&user));
    view! {
        <main class="screen admin settings">
            <header class="admin__header">
                <button type="button" class="button button--ghost" on:click=back>"← Zurück"</button>
                <h1>"Einstellungen"</h1>
            </header>
            <Show when=admin>
                <section class="card stack">
                    <h2>"Admin"</h2>
                    <p class="muted">"Zugangslinks, Konten und die Bereiche aller Apps."</p>
                    <div><a class="button" href="#admin">"Zum Adminbereich"</a></div>
                </section>
            </Show>
            <AccountSettings app=SPACE_APPS[0] />
        </main>
    }
}

/// Personal access links, the accounts, and all spaces of all apps in the data
/// repository with their names and when each was last changed.
#[component]
fn Admin(request: RwSignal<Option<SpaceRequest>>, #[prop(into)] on_back: Callback<()>) -> impl IntoView {
    let back = move |_| on_back.run(());
    view! {
        <main class="screen admin">
            <header class="admin__header">
                <button type="button" class="button button--ghost" on:click=back>"← Zurück"</button>
                <h1>"Admin"</h1>
            </header>
            <AdminGate app=SPACE_APPS[0]>
                <AdminContent request />
            </AdminGate>
        </main>
    }
}

#[component]
fn AdminContent(request: RwSignal<Option<SpaceRequest>>) -> impl IntoView {
    let token = RwSignal::new(String::new());
    let person = RwSignal::new(String::new());
    // Whom the link is for: their request names them.
    Effect::new(move |_| {
        if let Some(name) = request.with(|r| r.as_ref().map(|r| r.name.to_lowercase())) {
            person.set(name);
        }
    });
    let dismiss = move |_| {
        replace_url("#admin");
        person.set(String::new());
        request.set(None);
    };
    let refresh = RwSignal::new(0u32);
    let first = SPACE_APPS[0];
    let repo = format!("{}/{}", first.repo_owner, first.repo_name);
    // The link opens the home screen; from there every app signs in with it.
    let base = app_url();
    view! {
            {move || request.get().map(|r| view! {
                <section class="card stack">
                    <h2>"Anfrage von «" {r.name} "»"</h2>
                    {(!r.message.is_empty()).then(|| view! { <p class="ticket__text">{r.message}</p> })}
                    <p class="muted">"Erstelle unten einen Zugangslink und schick ihn der Person zurück."</p>
                    <div><button type="button" class="button button--ghost" on:click=dismiss>"Anfrage schliessen"</button></div>
                </section>
            })}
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

/// Says that a row leads somewhere.
fn chevron() -> impl IntoView {
    view! {
        <svg class="more__chevron" viewBox="0 0 24 24" width="20" height="20" aria-hidden="true" fill="none"
            stroke="currentColor" stroke-width="2.2" stroke-linecap="round" stroke-linejoin="round">
            <path d="M9 5l7 7-7 7" />
        </svg>
    }
}

#[component]
fn Home() -> impl IntoView {
    let user = signed_in_user();
    view! {
        <main class="screen">
            <header class="topbar">
                {match user {
                    Some(user) => view! {
                        <p class="topbar__user">"Angemeldet als " <strong>{user}</strong></p>
                        <a class="topbar__settings" href="#einstellungen" aria-label="Einstellungen" title="Einstellungen">
                            {gear_icon()}
                        </a>
                    }
                    .into_any(),
                    None => view! {
                        <p class="topbar__user">"Nicht angemeldet"</p>
                        <a class="topbar__sign-in" href="#anmelden">"Anmelden"</a>
                    }
                    .into_any(),
                }}
            </header>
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
            <nav class="more" aria-label="Neuigkeiten, Feedback und Infos">
                <a class="more__item" href=news::HASH>
                    <span class="more__icon">{news::icon()}</span>
                    <span class="more__text">
                        <strong>"Neuigkeiten"</strong>
                        <span>"Was in den Apps neu ist"</span>
                    </span>
                    {news::unseen_badge()}
                    {chevron()}
                </a>
                <a class="more__item" href=tickets::HASH>
                    <span class="more__icon">{tickets::icon()}</span>
                    <span class="more__text">
                        <strong>"Feedback geben"</strong>
                        <span>"Fehler melden, Ideen und Wünsche"</span>
                    </span>
                    {chevron()}
                </a>
                <a class="more__item" href=info::HASH>
                    <span class="more__icon">{info::icon()}</span>
                    <span class="more__text">
                        <strong>"Über die Apps"</strong>
                        <span>"Installieren, Daten und Zugang"</span>
                    </span>
                    {chevron()}
                </a>
            </nav>
        </main>
    }
}
