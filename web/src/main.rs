//! Mahlzeitenplan in the browser: Leptos user interface on top of `mahlzeiten-core`.
//!
//! Two ways to keep a plan: locally in a file (like the budget app) or shared
//! through the encrypted GitHub data repository (crate `spaces-web`). A device
//! can be logged in to several households and switches between them in the
//! header; the start page offers both modes.

mod browser;
mod components;
mod device;
mod doc_editor;
mod file_access;
mod photos;
mod plan_ctx;
mod public_api;
mod working_copy;

use leptos::prelude::*;
use leptos::task::spawn_local;
use mahlzeiten_core::links::{DeviceAccess, SpaceRequest, parse_invite, parse_request};
use mahlzeiten_core::storage::REGISTRY_FORMAT;
use mahlzeiten_core::storage::plan_document::{create_document, file_name_for};
use mahlzeiten_core::{MealPlan, create_empty_plan, create_example_plan};
use spaces_core::device::SpaceList;
use spaces_web::components::admin::AdminView;
use spaces_web::components::gate::{Starter, space_gate};
use spaces_web::components::switcher::{SpaceNav, provide_space_nav};
use spaces_web::{SpaceApp, Words};

use browser::{load_setting, location_hash, now_iso, replace_url, store_setting, window};
use components::local_workspace::LocalWorkspace;
use components::shared_workspace::SharedWorkspace;
use components::start_screen::StartScreen;
use doc_editor::Session;

/// The same repository, keys and storage as before the shared code moved to `spaces-web`.
static APP: SpaceApp = SpaceApp {
    title: "Mahlzeitenplan",
    storage_prefix: "meal-plan-app",
    repo_owner: "stemstem5000",
    repo_name: "app-data",
    data_dir: "meals",
    registry_format: REGISTRY_FORMAT,
    admin_key: ("2NmzGh9nMk8sJcW8bzJ69SrQqWL13Xv4eucPrsJll80", "TJVpRU0DTXWoOPvLSIJHVUKooGYolEmKEr0XS6eDZrc"),
    words: Words {
        space: "Haushalt",
        spaces: "Haushalte",
        of_space: "eures Haushalts",
        content: "euren Plan",
        example: "WG Bern",
        this_space: "Dieser Haushalt",
        a_new_space: "einen neuen Haushalt",
        another_space: "Weiteren Haushalt",
    },
};

const STARTER: Starter<MealPlan> = Starter {
    option: Some("Mit Beispielgerichten starten"),
    document: |examples| if examples { create_example_plan() } else { create_empty_plan() },
};

#[derive(Clone)]
enum View {
    Start,
    Local(Box<Session>),
    Shared,
    Admin(Option<SpaceRequest>),
}

const LAST_MODE_KEY: &str = "meal-plan-app:last-mode";

/// The address without hash and query… but with the path, for clearing secrets from the address bar.
fn path_only() -> String {
    let location = window().location();
    format!("{}{}", location.pathname().unwrap_or_default(), location.search().unwrap_or_default())
}

/// An invite link opened in the browser: add the household and remove the secret from the address bar.
fn accept_invite_from_url() -> Option<DeviceAccess> {
    let access = parse_invite(&location_hash())?;
    replace_url(&path_only());
    Some(access)
}

fn join(spaces: RwSignal<SpaceList>, access: &DeviceAccess) {
    spaces.update(|list| list.add(access));
    spaces_web::device::store_spaces(&spaces.get_untracked());
}

/// The admin area, for #admin or a household's request link.
fn admin_view() -> Option<View> {
    let hash = location_hash();
    if hash == "#admin" {
        return Some(View::Admin(None));
    }
    parse_request(&hash).map(|request| View::Admin(Some(request)))
}

/// Where the app opens: the admin area, a fresh invitation, the shared plan last used, or the start page.
fn initial_view(spaces: RwSignal<SpaceList>) -> View {
    if let Some(admin) = admin_view() {
        return admin;
    }
    if let Some(access) = accept_invite_from_url() {
        join(spaces, &access);
        return View::Shared;
    }
    if spaces.with_untracked(|l| l.active().is_some()) && load_setting(LAST_MODE_KEY).as_deref() != Some("local") {
        View::Shared
    } else {
        View::Start
    }
}

/// A new, not yet saved local document.
fn new_session(name: &str, plan: MealPlan) -> Session {
    let document = create_document(name, plan, "Neuer Plan", &now_iso());
    let file_name = file_name_for(&document.name);
    Session { document, target: None, file_name, saved_to_file: false, draft: None }
}

#[component]
fn App() -> impl IntoView {
    let spaces = RwSignal::new(spaces_web::device::load_spaces());
    let view = RwSignal::new_local(initial_view(spaces));
    let save_spaces = move || spaces_web::device::store_spaces(&spaces.get_untracked());

    let on_hash = window_event_listener_untyped("hashchange", move |_| {
        if let Some(admin) = admin_view() {
            view.set(admin);
        } else if let Some(access) = accept_invite_from_url() {
            join(spaces, &access);
            view.set(View::Shared);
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
    provide_space_nav(SpaceNav {
        list: spaces.into(),
        select: Callback::new(move |id: String| {
            spaces.update(|l| {
                l.activate(&id);
            });
            save_spaces();
            view.set(View::Shared);
        }),
        add: Callback::new(move |()| to_start()),
    });

    let start_screen = move || {
        view! {
            <StartScreen
                working_copy=working_copy::load_working_copy()
                spaces=spaces.with_untracked(|l| l.spaces.clone())
                on_start_local=move |session: Session| view.set(View::Local(Box::new(session)))
                on_create_local=move |(name, plan): (String, MealPlan)| view.set(View::Local(Box::new(new_session(&name, plan))))
                on_open_shared=move |id: String| {
                    spaces.update(|l| { l.activate(&id); });
                    save_spaces();
                    view.set(View::Shared);
                }
                on_join=move |next: DeviceAccess| {
                    join(spaces, &next);
                    view.set(View::Shared);
                } />
        }
        .into_any()
    };

    // The open household; the gate is built anew when another one is opened.
    let active = Memo::new(move |_| spaces.with(|l| l.active().cloned()));
    let active_id = Memo::new(move |_| active.with(|a| a.as_ref().map(|k| k.id.clone())));
    let shared = move || {
        active_id.track();
        let Some(known) = active.get_untracked() else { return start_screen() };
        let id = known.id.clone();
        let leave = Callback::new(move |()| {
            spaces.update(|l| l.remove(&id));
            let id = id.clone();
            spawn_local(async move { spaces_web::device::clear_key(&id).await });
            save_spaces();
            if spaces.with_untracked(|l| l.active().is_none()) {
                to_start();
            }
        });
        let label_id = known.id.clone();
        let on_label = move |label: String| {
            let changed = spaces.try_update(|l| l.set_label(&label_id, &label)).unwrap_or(false);
            if changed {
                save_spaces();
            }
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
        space_gate(known, STARTER, on_label, leave, header, move |opened| {
            view! { <SharedWorkspace opened on_leave=leave on_home=move || to_start() /> }
        })
        .into_any()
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
    spaces_web::configure(&APP);
    browser::install_unload_warning();
    leptos::mount::mount_to_body(App);
}
