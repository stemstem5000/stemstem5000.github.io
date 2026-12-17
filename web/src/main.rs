//! Budget in the browser: Leptos user interface on top of `budget-core`.
//!
//! Two ways to keep a budget: in a file of your own (opened and saved on this
//! device) or in a shared, encrypted space on GitHub (crate `spaces-web`),
//! for one person or several. A device can know several shared budgets, e.g.
//! a personal and a household one, and switches between them in the header.

mod browser;
mod components;
mod draft;
mod editor;
mod file_access;
mod working_copy;

use budget_core::shared::REGISTRY_FORMAT;
use budget_core::storage::{create_document, file_name_for};
use budget_core::{Budget, create_empty_budget};
use leptos::prelude::*;
use spaces_core::links::{DeviceAccess, SpaceRequest, parse_request};
use spaces_web::browser::{location_hash, replace_url};
use spaces_web::components::admin::AdminView;
use spaces_web::components::gate::Starter;
use spaces_web::components::switcher::{SpaceNav, provide_space_nav};
use spaces_web::state::{Spaces, active_space, path_only, take_invite_from_url};
use spaces_web::{SpaceApp, Words};

use browser::{load_setting, store_setting};
use components::shared_workspace::SharedWorkspace;
use components::start_screen::StartScreen;
use components::wizard::BudgetWizard;
use components::workspace::DocumentWorkspace;
use editor::Session;

/// Same admin key as the meal planner; the registry's format keeps the apps apart.
static APP: SpaceApp = SpaceApp {
    title: "Budget",
    storage_prefix: "budget-app",
    repo_owner: "stemstem5000",
    repo_name: "app-data",
    data_dir: "budget",
    registry_format: REGISTRY_FORMAT,
    admin_key: ("2NmzGh9nMk8sJcW8bzJ69SrQqWL13Xv4eucPrsJll80", "TJVpRU0DTXWoOPvLSIJHVUKooGYolEmKEr0XS6eDZrc"),
    words: Words {
        space: "Budget",
        spaces: "Budgets",
        of_space: "des Budgets",
        content: "das Budget",
        example: "Haushalt Bern",
        this_space: "Dieses Budget",
        a_new_space: "ein neues Budget",
        another_space: "Weiteres Budget",
    },
};

const STARTER: Starter<Budget> = Starter { option: None, document: |_| create_empty_budget() };

const LAST_MODE_KEY: &str = "budget-app:last-mode";

#[derive(Clone)]
enum View {
    Start,
    Wizard(String),
    Workspace(Session),
    Shared,
    Admin(Option<SpaceRequest>),
}

/// A new, not yet saved document for a budget created by the user.
fn new_session(name: &str, budget: Budget, note: &str) -> Session {
    let document = create_document(name, budget, note, &browser::now_iso());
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

/// Where the app opens: the admin area, a fresh invitation, the shared budget last used, or the start page.
fn initial_view(spaces: Spaces) -> View {
    if let Some(admin) = admin_view() {
        return admin;
    }
    if let Some(access) = take_invite_from_url() {
        spaces.join(&access);
        return View::Shared;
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
    let open = move |session: Session| {
        view.set(View::Workspace(session));
        browser::scroll_to_top();
    };
    let to_start = move || view.set(View::Start);
    let open_shared = move |id: String| {
        spaces.activate(&id);
        view.set(View::Shared);
    };

    let on_hash = window_event_listener_untyped("hashchange", move |_| {
        if let Some(admin) = admin_view() {
            view.set(admin);
        } else if let Some(access) = take_invite_from_url() {
            spaces.join(&access);
            view.set(View::Shared);
        }
    });
    on_cleanup(move || on_hash.remove());

    // Remember the mode, so the app opens where it was left.
    Effect::new(move |_| match &*view.read() {
        View::Workspace(_) => {
            store_setting(LAST_MODE_KEY, "local");
        }
        View::Shared => {
            store_setting(LAST_MODE_KEY, "shared");
        }
        _ => {}
    });

    provide_space_nav(SpaceNav {
        list: spaces.list.into(),
        select: Callback::new(open_shared),
        add: Callback::new(move |()| to_start()),
    });

    let start = move || {
        let create_empty = move |(name, budget): (String, Budget)| open(new_session(&name, budget, "Neues Budget"));
        view! {
            <StartScreen
                working_copy=working_copy::load_working_copy()
                on_start=open
                on_create_empty=create_empty
                on_start_wizard=move |name| view.set(View::Wizard(name))
                spaces=spaces.all()
                on_open_shared=open_shared
                on_join=move |access: DeviceAccess| {
                    spaces.join(&access);
                    view.set(View::Shared);
                } />
        }
        .into_any()
    };
    let wizard = move |name: String| {
        let finish = move |(name, budget): (String, Budget)| open(new_session(&name, budget, "Erstellt mit Assistent"));
        view! { <BudgetWizard initial_name=name on_cancel=move |_| to_start() on_finish=finish /> }
    };
    let header = move || {
        view! {
            <header class="header">
                <div class="header__title">
                    <button type="button" class="button button--ghost" on:click=move |_| to_start()>"← Start"</button>
                    <h1 class="header__switcher"><spaces_web::components::switcher::SpaceSwitcher /></h1>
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
        View::Workspace(session) => view! { <DocumentWorkspace session on_close=move |_| to_start() /> }.into_any(),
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
