//! Backen in the browser: Leptos user interface on top of `backen-core`.
//!
//! Two ways to keep a recipe book: online, encrypted in the data repository
//! (crate `spaces-web`), one per space; or in a file on this device. A device
//! can know several books and switches between them in the header; the start
//! page offers both modes.

mod book_ctx;
mod browser;
mod components;
mod device;
mod doc_editor;
mod file_access;
mod photos;
mod public_api;
mod working_copy;

use backen_core::links::{SpaceRequest, parse_request};
use backen_core::storage::document::{create_document, file_name_for};
use backen_core::{RecipeBook, create_empty_book};
use leptos::prelude::*;
use spaces_web::components::admin::AdminView;
use spaces_web::components::gate::Starter;
use spaces_web::components::switcher::{SpaceNav, SpaceSwitcher, provide_space_nav};
use spaces_web::mode::is_online;
use spaces_web::state::{Arrival, Spaces, active_space, path_only, take_link_from_url};

use browser::{load_setting, location_hash, now_iso, replace_url, store_setting};
use components::local_workspace::LocalWorkspace;
use components::shared_workspace::SharedWorkspace;
use components::start_screen::StartScreen;
use doc_editor::Session;

/// Online books start empty; the example recipes are only offered for a book in a file.
const STARTER: Starter<RecipeBook> = Starter { option: None, document: |_| create_empty_book() };

#[derive(Clone)]
enum View {
    Start,
    Local(Box<Session>),
    Shared,
    Admin(Option<SpaceRequest>),
}

const LAST_MODE_KEY: &str = "backen-app:last-mode";

/// The admin area, for #admin or a request link.
fn admin_view() -> Option<View> {
    let hash = location_hash();
    if hash == "#admin" {
        return Some(View::Admin(None));
    }
    parse_request(&hash).map(|request| View::Admin(Some(request)))
}

/// Where the app opens: the admin area, a fresh invitation, the online book last used, or the start page.
fn initial_view(spaces: Spaces) -> View {
    if let Some(admin) = admin_view() {
        return admin;
    }
    match take_link_from_url(spaces) {
        Some(Arrival::Invite) => return View::Shared,
        Some(Arrival::Access) => return View::Start,
        None => {}
    }
    if is_online() && spaces.active().is_some() && load_setting(LAST_MODE_KEY).as_deref() != Some("local") {
        View::Shared
    } else {
        View::Start
    }
}

/// A new, not yet saved local document.
fn new_session(name: &str, book: RecipeBook) -> Session {
    let document = create_document(name, book, "Neues Rezeptbuch", &now_iso());
    let file_name = file_name_for(&document.name);
    Session { document, target: None, file_name, saved_to_file: false, draft: None }
}

#[component]
fn App() -> impl IntoView {
    let spaces = Spaces::load();
    let view = RwSignal::new_local(initial_view(spaces));

    let on_hash = window_event_listener_untyped("hashchange", move |_| {
        if let Some(admin) = admin_view() {
            view.set(admin);
        } else if let Some(arrival) = take_link_from_url(spaces) {
            view.set(if arrival == Arrival::Invite { View::Shared } else { View::Start });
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
            <StartScreen
                working_copy=working_copy::load_working_copy()
                spaces
                starter=STARTER
                on_start_local=move |session: Session| view.set(View::Local(Box::new(session)))
                on_create_local=move |(name, book): (String, RecipeBook)| view.set(View::Local(Box::new(new_session(&name, book))))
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
    spaces_web::configure(&backen_core::SPACE_APP);
    browser::install_unload_warning();
    leptos::mount::mount_to_body(App);
}
