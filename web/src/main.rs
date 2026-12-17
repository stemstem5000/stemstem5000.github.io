//! Finanzplan in the browser: Leptos user interface on top of `finanzapp-core`.
//!
//! Two ways to keep a plan: online, encrypted in the data repository (crate
//! `spaces-web`), for one person or shared with others; or in a file on this
//! device. A device can know several online plans and switches between them
//! in the header.

mod browser;
mod components;
mod draft;
mod editor;
mod file_access;
mod working_copy;

use finanzapp_core::shared::REGISTRY_FORMAT;
use finanzapp_core::storage::{create_document, file_name_for};
use finanzapp_core::{FinancialPlan, create_empty_plan};
use leptos::prelude::*;
use spaces_core::links::{SpaceRequest, parse_request};
use spaces_web::browser::{location_hash, replace_url};
use spaces_web::components::admin::AdminView;
use spaces_web::components::gate::Starter;
use spaces_web::components::switcher::{SpaceNav, SpaceSwitcher, provide_space_nav};
use spaces_web::state::{Arrival, Spaces, active_space, path_only, take_link_from_url};
use spaces_web::{SpaceApp, Words};

use browser::{load_setting, store_setting, today};
use components::shared_workspace::SharedWorkspace;
use components::start_screen::StartScreen;
use components::wizard::NewClientWizard;
use components::workspace::DocumentWorkspace;
use editor::Session;

/// Same data repository and admin key as the other apps; the folder keeps them apart.
static APP: SpaceApp = SpaceApp {
    title: "Finanzplan",
    storage_prefix: "finanzapp",
    repo_owner: "stemstem5000",
    repo_name: "app-data",
    data_dir: "finance",
    registry_format: REGISTRY_FORMAT,
    admin_key: ("2NmzGh9nMk8sJcW8bzJ69SrQqWL13Xv4eucPrsJll80", "TJVpRU0DTXWoOPvLSIJHVUKooGYolEmKEr0XS6eDZrc"),
    words: Words {
        space: "Finanzplan",
        spaces: "Finanzpläne",
        of_space: "des Finanzplans",
        content: "den Finanzplan",
        example: "Vorsorge Anna",
        this_space: "Dieser Finanzplan",
        a_new_space: "einen neuen Finanzplan",
        a_space: "einem Finanzplan",
    },
};

const STARTER: Starter<FinancialPlan> = Starter { option: None, document: |_| create_empty_plan(today().year) };

const LAST_MODE_KEY: &str = "finanzapp:last-mode";

#[derive(Clone)]
enum View {
    Start,
    Wizard(String),
    Workspace(Box<Session>),
    Shared,
    Admin(Option<SpaceRequest>),
}

/// A new, not yet saved document for a plan created by the user.
fn new_session(name: &str, plan: FinancialPlan, note: &str) -> Session {
    let document = create_document(name, plan, note, &browser::now_iso());
    Session { file_name: file_name_for(&document), document, target: None, saved_to_file: false, draft: None }
}

/// The admin area, for #admin or a request link.
fn admin_view() -> Option<View> {
    let hash = location_hash();
    if hash == "#admin" {
        return Some(View::Admin(None));
    }
    parse_request(&hash).map(|request| View::Admin(Some(request)))
}

/// Where the app opens: the admin area, a fresh link, the online plan last used, or the start page.
fn initial_view(spaces: Spaces) -> View {
    if let Some(admin) = admin_view() {
        return admin;
    }
    match take_link_from_url(spaces) {
        Some(Arrival::Invite) => return View::Shared,
        Some(Arrival::Access) => return View::Start,
        None => {}
    }
    if spaces.active().is_some() && load_setting(LAST_MODE_KEY).as_deref() == Some("shared") {
        View::Shared
    } else {
        View::Start
    }
}

#[component]
fn App() -> impl IntoView {
    let spaces = Spaces::load();
    // Sessions hold browser file handles, which are not thread-safe: keep the view local.
    let view = RwSignal::new_local(initial_view(spaces));
    let open = move |session: Session| view.set(View::Workspace(Box::new(session)));
    let to_start = move || view.set(View::Start);
    let open_shared = move |id: String| {
        spaces.activate(&id);
        view.set(View::Shared);
    };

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
        View::Workspace(_) => store_setting(LAST_MODE_KEY, "local"),
        View::Shared => store_setting(LAST_MODE_KEY, "shared"),
        _ => {}
    });

    provide_space_nav(SpaceNav {
        list: spaces.list.into(),
        select: Callback::new(open_shared),
        add: Callback::new(move |()| to_start()),
    });

    let start = move || {
        let create_empty = move |(name, plan): (String, FinancialPlan)| open(new_session(&name, plan, "Neuer Plan"));
        view! {
            <StartScreen
                working_copy=working_copy::load_working_copy()
                on_start=open
                on_create_empty=create_empty
                on_start_wizard=move |name| view.set(View::Wizard(name))
                spaces
                starter=STARTER
                on_open_shared=open_shared />
        }
        .into_any()
    };
    let wizard = move |name: String| {
        let finish =
            move |(name, plan): (String, FinancialPlan)| open(new_session(&name, plan, "Erstellt mit Assistent"));
        view! { <NewClientWizard initial_name=name on_cancel=move |_| to_start() on_finish=finish /> }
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
        active_space(spaces, STARTER, start, header, move |opened, leave| {
            view! { <SharedWorkspace opened on_leave=leave on_home=move || to_start() /> }
        })
    };

    move || match view.get() {
        View::Start => start(),
        View::Wizard(name) => wizard(name).into_any(),
        View::Workspace(session) => {
            view! { <DocumentWorkspace session=*session on_close=move |_| to_start() /> }.into_any()
        }
        View::Shared => shared().into_any(),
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
    }
}

fn main() {
    console_error_panic_hook::set_once();
    spaces_web::configure(&APP);
    browser::install_unload_warning();
    leptos::mount::mount_to_body(App);
}
