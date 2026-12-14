//! Finanzplan in the browser: Leptos user interface on top of `finanzapp-core`.

mod browser;
mod components;
mod editor;
mod file_access;
mod working_copy;

use finanzapp_core::FinancialPlan;
use finanzapp_core::storage::{create_document, file_name_for};
use leptos::prelude::*;

use components::start_screen::StartScreen;
use components::wizard::NewClientWizard;
use components::workspace::DocumentWorkspace;
use editor::Session;

#[derive(Clone)]
enum View {
    Start,
    Wizard(String),
    Workspace(Session),
}

/// A new, not yet saved document for a plan created by the user.
fn new_session(name: &str, plan: FinancialPlan, note: &str) -> Session {
    let document = create_document(name, plan, note, &browser::now_iso());
    Session { file_name: file_name_for(&document), document, target: None, saved_to_file: false, draft: None }
}

#[component]
fn App() -> impl IntoView {
    // Sessions hold browser file handles, which are not thread-safe: keep the view local.
    let view = RwSignal::new_local(View::Start);
    let open = move |session: Session| view.set(View::Workspace(session));
    let to_start = move |_| view.set(View::Start);

    let start = move || {
        let create_empty = move |(name, plan): (String, FinancialPlan)| open(new_session(&name, plan, "Neuer Mandant"));
        view! {
            <StartScreen
                working_copy=working_copy::load_working_copy()
                on_start=open
                on_create_empty=create_empty
                on_start_wizard=move |name| view.set(View::Wizard(name))
            />
        }
    };
    let wizard = move |name: String| {
        let finish =
            move |(name, plan): (String, FinancialPlan)| open(new_session(&name, plan, "Erstellt mit Assistent"));
        view! { <NewClientWizard initial_name=name on_cancel=to_start on_finish=finish /> }
    };

    move || match view.get() {
        View::Start => start().into_any(),
        View::Wizard(name) => wizard(name).into_any(),
        View::Workspace(session) => view! { <DocumentWorkspace session on_close=to_start /> }.into_any(),
    }
}

fn main() {
    console_error_panic_hook::set_once();
    browser::install_unload_warning();
    leptos::mount::mount_to_body(App);
}
