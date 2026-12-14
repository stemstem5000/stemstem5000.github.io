//! Budget in the browser: Leptos user interface on top of `budget-core`.

mod browser;
mod components;
mod editor;
mod file_access;
mod working_copy;

use budget_core::Budget;
use budget_core::storage::{create_document, file_name_for};
use leptos::prelude::*;

use components::start_screen::StartScreen;
use components::wizard::BudgetWizard;
use components::workspace::DocumentWorkspace;
use editor::Session;

#[derive(Clone)]
enum View {
    Start,
    Wizard(String),
    Workspace(Session),
}

/// A new, not yet saved document for a budget created by the user.
fn new_session(name: &str, budget: Budget, note: &str) -> Session {
    let document = create_document(name, budget, note, &browser::now_iso());
    Session { file_name: file_name_for(&document), document, target: None, saved_to_file: false, draft: None }
}

#[component]
fn App() -> impl IntoView {
    // Sessions hold browser file handles, which are not thread-safe: keep the view local.
    let view = RwSignal::new_local(View::Start);
    let open = move |session: Session| {
        view.set(View::Workspace(session));
        browser::scroll_to_top();
    };
    let to_start = move |_| view.set(View::Start);

    let start = move || {
        let create_empty = move |(name, budget): (String, Budget)| open(new_session(&name, budget, "Neues Budget"));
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
        let finish = move |(name, budget): (String, Budget)| open(new_session(&name, budget, "Erstellt mit Assistent"));
        view! { <BudgetWizard initial_name=name on_cancel=to_start on_finish=finish /> }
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
