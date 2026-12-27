//! Home screen in the browser: a Leptos view of the apps in `hub-core`, at
//! `#einstellungen` whether each app works online or locally and the settings
//! of the account (recovery key, password, username), and at `#admin` personal access links, the accounts and the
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

use hub_core::apps;
use leptos::prelude::*;
use spaces_core::lang::{Lang, lang, tr};
use spaces_core::links::{SpaceRequest, parse_access, parse_request};
use spaces_web::SpaceApp;
use spaces_web::account::{note_app, signed_in_user};
use spaces_web::browser::{app_url, location_hash, replace_url, scroll_to_top, window};
use spaces_web::components::access::AccessCard;
use spaces_web::components::account_pages::{RequestPage, SettingsPage, SignInPage};
use spaces_web::components::admin::{
    AccessLinkForm, AccountOverview, AdminGate, Shown, ShownBar, SpaceOverview, StorageUsage,
};
use spaces_web::components::invitations::{load_waiting, waiting_cards};
use spaces_web::components::login_gate::LoginGate;
use spaces_web::components::start::AccountLink;
use spaces_web::device::{drop_old_tokens, store_grant};
use spaces_web::launch::mark_hub_shown;
use spaces_web::mode::{REQUEST_HASH, SIGN_IN_HASH};
use spaces_web::state::fill_space_lists;

/// The apps with shared spaces. The first one (Budget) also reads the accounts, so it stays first.
static SPACE_APPS: [&SpaceApp; 5] = [
    &budget_core::SPACE_APP,
    &finanzapp_core::SPACE_APP,
    &mahlzeiten_core::SPACE_APP,
    &backen_core::SPACE_APP,
    &einkaufen_core::SPACE_APP,
];

fn main() {
    console_error_panic_hook::set_once();
    // The apps opened from here lead to each other, also when the hub is installed.
    mark_hub_shown();
    window_event_listener_untyped("pageshow", |_| mark_hub_shown());
    // Signing in here works like in Budget: same accounts, same data repository.
    spaces_web::configure(SPACE_APPS[0]);
    for app in SPACE_APPS {
        note_app(app);
    }
    mount_to_body(|| view! { <Root /><LoginGate /> });
}

/// Which page the address shows.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Page {
    Home,
    SignIn,
    Request,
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
        hash if hash.starts_with(SIGN_IN_HASH) => Page::SignIn,
        hash if hash.starts_with(REQUEST_HASH) => Page::Request,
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
    drop_old_tokens();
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
        Page::SignIn => {
            let next = came_from().map_or("/".to_owned(), |app| format!("/{}/", app.data_dir));
            view! { <SignInPage welcomed next on_back=leave /> }.into_any()
        }
        Page::Request => view! { <RequestPage on_back=leave /> }.into_any(),
        Page::Tickets => view! { <tickets::TicketsPage on_back=leave /> }.into_any(),
        Page::News => view! { <news::NewsPage on_back=leave /> }.into_any(),
        Page::Info => view! { <info::InfoPage on_back=leave /> }.into_any(),
        Page::Home => view! { <Home /> }.into_any(),
    }
}

/// The app someone came from to sign in: `#anmelden/<folder>`, from apps of before they had the page themselves.
fn came_from() -> Option<&'static SpaceApp> {
    let hash = location_hash();
    let (_, folder) = hash.split_once('/')?;
    SPACE_APPS.into_iter().find(|app| app.data_dir == folder)
}

/// How each app works on this device and the account's settings; for admins also the way to the admin area.
#[component]
fn Settings(#[prop(into)] on_back: Callback<()>) -> impl IntoView {
    // Only the way there: the admin area checks the account itself.
    let admin = move || signed_in_user().is_some_and(|user| spaces_core::account::is_admin(&user));
    view! {
        <SettingsPage apps=SPACE_APPS.to_vec() on_back>
            <Show when=admin>
                <section class="card stack">
                    <h2>{tr("Admin", "Admin")}</h2>
                    <p class="muted">{tr("Konten, die Bereiche aller Apps und Zugangslinks.", "Accounts, the spaces of all apps and access links.")}</p>
                    <div><a class="button" href="#admin">{tr("Zum Adminbereich", "To the admin area")}</a></div>
                </section>
            </Show>
        </SettingsPage>
    }
}

/// The pages of the admin area.
#[derive(Clone, Copy, PartialEq, Eq)]
enum AdminTab {
    Accounts,
    Spaces,
    Access,
}

/// The accounts, all spaces of all apps in the data repository, and personal access links.
#[component]
fn Admin(request: RwSignal<Option<SpaceRequest>>, #[prop(into)] on_back: Callback<()>) -> impl IntoView {
    let back = move |_| on_back.run(());
    view! {
        <main class="screen admin">
            <header class="admin__header">
                <button type="button" class="button button--ghost" on:click=back>{tr("← Zurück", "← Back")}</button>
                <h1>{tr("Admin", "Admin")}</h1>
            </header>
            <AdminGate app=SPACE_APPS[0]>
                <AdminContent request />
            </AdminGate>
        </main>
    }
}

#[component]
fn AdminContent(request: RwSignal<Option<SpaceRequest>>) -> impl IntoView {
    let tab = RwSignal::new(AdminTab::Accounts);
    let person = RwSignal::new(String::new());
    // Whom the link is for: their request names them.
    Effect::new(move |_| {
        if let Some(name) = request.with(|r| r.as_ref().map(|r| r.name.to_lowercase())) {
            person.set(name);
            tab.set(AdminTab::Access);
        }
    });
    let dismiss = move |_| {
        replace_url("#admin");
        person.set(String::new());
        request.set(None);
    };
    let choice = move |value: AdminTab, label: &'static str| {
        view! {
            <button type="button" class="button" class:button--selected=move || tab.get() == value
                aria-pressed=move || (tab.get() == value).to_string() on:click=move |_| tab.set(value)>{label}</button>
        }
    };
    let accounts = Shown::new();
    let spaces = Shown::new();
    // Reading every space takes a while: only once someone looks, and then it stays.
    let spaces_seen =
        Memo::new(move |seen: Option<&bool>| seen.copied().unwrap_or(false) || tab.get() == AdminTab::Spaces);
    view! {
        <nav class="button-row" aria-label=tr("Adminbereich", "Admin area")>
            {choice(AdminTab::Accounts, tr("Konten", "Accounts"))}
            {choice(AdminTab::Spaces, tr("Bereiche", "Spaces"))}
            {choice(AdminTab::Access, tr("Zugang geben", "Give access"))}
        </nav>
        <div class="admin__page" hidden=move || tab.get() != AdminTab::Accounts>
            <StorageUsage app=SPACE_APPS[0] shown=accounts />
            <ShownBar shown=accounts />
            <AccountOverview app=SPACE_APPS[0] shown=accounts />
        </div>
        <div class="admin__page" hidden=move || tab.get() != AdminTab::Spaces>
            <ShownBar shown=spaces />
            <Show when=move || spaces_seen.get()>
                {SPACE_APPS.into_iter().map(|app| view! { <SpaceOverview app shown=spaces /> }).collect_view()}
            </Show>
        </div>
        <div class="admin__page" hidden=move || tab.get() != AdminTab::Access>
            {move || request.get().map(|r| view! {
                <section class="card stack">
                    <h2>{tr("Anfrage von «", "Request from “")} {r.name} {tr("»", "”")}</h2>
                    {(!r.message.is_empty()).then(|| view! { <p class="ticket__text">{r.message}</p> })}
                    <p class="muted">{tr("Erstelle unten einen Zugangslink und schick ihn der Person zurück.", "Create an access link below and send it back to the person.")}</p>
                    <div><button type="button" class="button button--ghost" on:click=dismiss>{tr("Anfrage schliessen", "Close request")}</button></div>
                </section>
            })}
            // The link opens the home screen; from there every app signs in with it.
            <AccessLinkForm base=app_url() app=SPACE_APPS[0] person />
        </div>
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

/// The invitations to spaces of any app; accepting one leads to its app.
fn invitations() -> impl IntoView {
    let waiting = RwSignal::new(Vec::new());
    load_waiting(waiting);
    let accepted = RwSignal::new(None::<(&'static SpaceApp, String)>);
    let on_accepted = Callback::new(move |(app, _, name): (&'static SpaceApp, String, String)| {
        leptos::task::spawn_local(async move {
            // The app then shows the new space at once.
            fill_space_lists().await;
            accepted.try_set(Some((app, name)));
        });
    });
    view! {
        {move || accepted.get().map(|(app, name)| view! {
            <p class="banner" role="status">
                {tr("«", "“")} {name} {tr("» ist jetzt in deinem Konto. ", "” is now in your account. ")}
                <a href=format!("/{}/", app.data_dir)>{app.title()} {tr(" öffnen", ": open")}</a>
            </p>
        })}
        {waiting_cards(waiting, SPACE_APPS.to_vec(), false, on_accepted)}
    }
}

#[component]
fn Home() -> impl IntoView {
    let user = signed_in_user();
    view! {
        <main class="screen">
            <header class="topbar">
                {user.is_none().then(|| view! { <p class="topbar__user">{tr("Nicht angemeldet", "Not signed in")}</p> })}
                <span class="topbar__actions">
                    {user.is_none().then(|| view! { <a class="topbar__sign-in" href="#anmelden">{tr("Anmelden", "Sign in")}</a> })}
                    // Also without an account: here an app is set to work locally.
                    <AccountLink />
                </span>
            </header>
            <Show when=move || signed_in_user().is_some()>
                <div class="admin login-hint"><AccessCard />{invitations()}</div>
            </Show>
            <nav class="apps" aria-label=tr("Applikationen", "Apps")>
                {apps()
                    .into_iter()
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
            // Until they are translated, too.
            {(lang() == Lang::English).then(|| view! {
                <p class="muted apps-note">"Finances, Cooking, Baking and Shopping are still in German. English will follow."</p>
            })}
            <nav class="more" aria-label=tr("Neuigkeiten, Feedback und Infos", "News, feedback and information")>
                <a class="more__item" href=news::HASH>
                    <span class="more__icon">{news::icon()}</span>
                    <span class="more__text">
                        <strong>{tr("Neuigkeiten", "News")}</strong>
                        <span>{tr("Was in den Apps neu ist", "What is new in the apps")}</span>
                    </span>
                    {news::unseen_badge()}
                    {chevron()}
                </a>
                <a class="more__item" href=tickets::HASH>
                    <span class="more__icon">{tickets::icon()}</span>
                    <span class="more__text">
                        <strong>{tr("Feedback geben", "Give feedback")}</strong>
                        <span>{tr("Fehler melden, Ideen und Wünsche", "Report bugs, ideas and wishes")}</span>
                    </span>
                    {chevron()}
                </a>
                <a class="more__item" href=info::HASH>
                    <span class="more__icon">{info::icon()}</span>
                    <span class="more__text">
                        <strong>{tr("Über die Apps", "About the apps")}</strong>
                        <span>{tr("Installieren, Daten und Zugang", "Installing, data and access")}</span>
                    </span>
                    {chevron()}
                </a>
            </nav>
        </main>
    }
}
