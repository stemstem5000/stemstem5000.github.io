//! Einkaufen in the browser: Leptos user interface on top of `einkaufen-core`.
//!
//! Two ways to keep a shopping list: online, encrypted in the data repository
//! (crate `spaces-web`), one per space; or in a file on this device. A device
//! can know several lists and switches between them in the header; the start
//! page offers both modes.

mod browser;
mod components;
mod doc_editor;
mod file_access;
mod list_ctx;
mod working_copy;

use einkaufen_core::links::{SpaceRequest, parse_request};
use einkaufen_core::storage::document::{create_document, file_name_for};
use einkaufen_core::{ShoppingList, create_empty_list};
use leptos::prelude::*;
use recipes::shopping_link::ToShopping;
use spaces_web::components::admin::AdminView;
use spaces_web::components::gate::Starter;
use spaces_web::components::login_gate::LoginGate;
use spaces_web::components::switcher::{SpaceNav, SpaceSwitcher, provide_space_nav};
use spaces_web::mode::is_online;
use spaces_web::state::{Spaces, active_space, path_only, take_link_from_url};

use browser::{load_setting, location_hash, now_iso, replace_url, store_setting};
use components::local_workspace::LocalWorkspace;
use components::shared_workspace::SharedWorkspace;
use components::start_screen::StartScreen;
use components::take_dialog::{Take, Waiting};
use doc_editor::Session;

const STARTER: Starter<ShoppingList> = Starter { option: None, document: |_| create_empty_list(), suggest: None };

#[derive(Clone)]
enum View {
    Start,
    Local(Box<Session>),
    Shared,
    Admin(Option<SpaceRequest>),
}

const LAST_MODE_KEY: &str = "einkaufen-app:last-mode";

/// The admin area, for #admin or a request link.
fn admin_view() -> Option<View> {
    let hash = location_hash();
    if hash == "#admin" {
        return Some(View::Admin(None));
    }
    parse_request(&hash).map(|request| View::Admin(Some(request)))
}

/// Something sent by Kochen or Backen: waits until a list is open. True if there was something.
fn take_sent(waiting: Waiting) -> bool {
    let Some(sent) = ToShopping::from_hash(&location_hash()) else { return false };
    // Reloading the page does not bring it again.
    replace_url(&path_only());
    waiting.0.set(Some(Take::Sent(sent)));
    true
}

/// Where the app opens: the admin area, the start page for a link, the online list last used, or the start page.
fn initial_view(spaces: Spaces, waiting: Waiting) -> View {
    if let Some(admin) = admin_view() {
        return admin;
    }
    if take_link_from_url(spaces) {
        return View::Start;
    }
    if is_online() && spaces.active().is_some() && take_sent(waiting) {
        return View::Shared;
    }
    take_sent(waiting);
    if is_online() && spaces.active().is_some() && load_setting(LAST_MODE_KEY).as_deref() != Some("local") {
        View::Shared
    } else {
        View::Start
    }
}

/// A new, not yet saved local document.
fn new_session(name: &str, list: ShoppingList) -> Session {
    let document = create_document(name, list, "Neue Liste", &now_iso());
    let file_name = file_name_for(&document.name);
    Session { document, target: None, file_name, saved_to_file: false, draft: None }
}

#[component]
fn App() -> impl IntoView {
    let spaces = Spaces::load();
    let waiting = Waiting(RwSignal::new(None));
    provide_context(waiting);
    let view = RwSignal::new_local(initial_view(spaces, waiting));

    let on_hash = window_event_listener_untyped("hashchange", move |_| {
        if let Some(admin) = admin_view() {
            view.set(admin);
        } else if take_link_from_url(spaces) {
            view.set(View::Start);
        } else {
            take_sent(waiting);
        }
    });
    on_cleanup(move || on_hash.remove());

    // Remember the mode, so the app opens where it was left.
    Effect::new(move |_| match &*view.read() {
        View::Local(_) => {
            store_setting(LAST_MODE_KEY, "local");
        }
        View::Shared => {
            store_setting(LAST_MODE_KEY, "shared");
        }
        _ => {}
    });

    let to_start = move || view.set(View::Start);
    let open_shared = move |id: String| {
        spaces.activate(&id);
        view.set(View::Shared);
    };
    provide_space_nav(SpaceNav {
        list: spaces.list.into(),
        select: Callback::new(open_shared),
        add: Callback::new(move |()| to_start()),
    });

    let start_screen = move || {
        view! {
            {move || waiting.0.with(|w| matches!(w, Some(Take::Sent(_)))).then(|| view! {
                <p class="banner sent-note" role="status">"Öffne oder erstelle eine Liste, dann kommen die Zutaten."</p>
            })}
            <StartScreen
                working_copy=working_copy::load_working_copy()
                spaces
                starter=STARTER
                on_start_local=move |session: Session| view.set(View::Local(Box::new(session)))
                on_create_local=move |(name, list): (String, ShoppingList)| view.set(View::Local(Box::new(new_session(&name, list))))
                on_open_shared=open_shared />
        }
        .into_any()
    };
    let header = move || {
        view! {
            <header class="header">
                <div class="header__title">
                    <button type="button" class="button button--ghost" on:click=move |_| to_start()>"← Start"</button>
                    <h1 class="header__switcher"><SpaceSwitcher /></h1>
                </div>
            </header>
        }
        .into_any()
    };
    let shared = move || {
        active_space(spaces, STARTER, start_screen, header, move |opened, leave| {
            view! { <SharedWorkspace opened on_leave=leave on_home=move || to_start() /> }
        })
    };

    move || match view.get() {
        View::Admin(request) => view! {
            <AdminView request
                on_request_done=move || {
                    replace_url(&format!("{}#admin", path_only()));
                    view.set(View::Admin(None));
                }
                on_back=move || {
                    replace_url(&path_only());
                    to_start();
                } />
        }
        .into_any(),
        View::Local(session) => view! { <LocalWorkspace session=*session on_close=to_start /> }.into_any(),
        View::Shared => shared().into_any(),
        View::Start => start_screen(),
    }
}

fn main() {
    console_error_panic_hook::set_once();
    spaces_web::configure(&einkaufen_core::SPACE_APP);
    browser::install_unload_warning();
    leptos::mount::mount_to_body(|| view! { <App /><LoginGate only_online=true /> });
}
