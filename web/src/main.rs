//! Mahlzeitenplan in the browser: Leptos user interface on top of `mahlzeiten-core`.
//!
//! Two ways to keep a plan: locally in a file (like the budget app) or shared
//! through the encrypted GitHub data repository. A device logged in to a
//! shared household opens it directly; the start page offers both modes.

mod browser;
mod components;
mod device;
mod doc_editor;
mod file_access;
mod household_editor;
mod idb;
mod photos;
mod plan_ctx;
mod public_api;
mod store;
mod web_crypto;
mod working_copy;

use leptos::prelude::*;
use leptos::task::spawn_local;
use mahlzeiten_core::MealPlan;
use mahlzeiten_core::links::{DeviceAccess, HouseholdRequest, parse_invite, parse_request};
use mahlzeiten_core::storage::plan_document::{create_document, file_name_for};

use browser::{load_setting, location_hash, now_iso, replace_url, store_setting, window};
use components::admin::AdminView;
use components::gate::HouseholdGate;
use components::local_workspace::LocalWorkspace;
use components::start_screen::StartScreen;
use doc_editor::Session;

#[derive(Clone)]
enum View {
    Start,
    Local(Box<Session>),
    Shared,
    Admin(Option<HouseholdRequest>),
}

const LAST_MODE_KEY: &str = "meal-plan-app:last-mode";

/// The address without hash and query… but with the path, for clearing secrets from the address bar.
fn path_only() -> String {
    let location = window().location();
    format!("{}{}", location.pathname().unwrap_or_default(), location.search().unwrap_or_default())
}

/// An invite link opened in the browser: remember it and remove the secret from the address bar. True if there was one.
fn accept_invite_from_url() -> bool {
    let Some(access) = parse_invite(&location_hash()) else { return false };
    device::store_access(&access);
    replace_url(&path_only());
    true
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
fn initial_view() -> View {
    if let Some(admin) = admin_view() {
        return admin;
    }
    if accept_invite_from_url() {
        return View::Shared;
    }
    if device::load_access().is_some() && load_setting(LAST_MODE_KEY).as_deref() != Some("local") {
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
    let view = RwSignal::new_local(initial_view());
    let access = RwSignal::new(device::load_access());

    let on_hash = window_event_listener_untyped("hashchange", move |_| {
        if let Some(admin) = admin_view() {
            view.set(admin);
        } else if accept_invite_from_url() {
            access.set(device::load_access());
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
    let start_screen = move || {
        view! {
            <StartScreen
                working_copy=working_copy::load_working_copy()
                logged_in=access.with_untracked(Option::is_some)
                on_start_local=move |session: Session| view.set(View::Local(Box::new(session)))
                on_create_local=move |(name, plan): (String, MealPlan)| view.set(View::Local(Box::new(new_session(&name, plan))))
                on_open_shared=move || view.set(View::Shared)
                on_join=move |next: DeviceAccess| {
                    device::store_access(&next);
                    access.set(Some(next));
                    view.set(View::Shared);
                } />
        }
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
        View::Shared => match access.get_untracked() {
            None => start_screen(),
            Some(current) => {
                let id = current.household_id.clone();
                let leave = move || {
                    let id = id.clone();
                    spawn_local(async move { device::clear_key(&id).await });
                    device::clear_access();
                    access.set(None);
                    to_start();
                };
                view! { <HouseholdGate access=current on_leave=leave on_home=to_start /> }.into_any()
            }
        },
        View::Start => start_screen(),
    }
}

fn main() {
    console_error_panic_hook::set_once();
    browser::install_unload_warning();
    leptos::mount::mount_to_body(App);
}
