//! A budget in a shared, encrypted space: overview, inputs, and «Mehr» with
//! invitation, file copy, import, logout and versions. Saving, versions and
//! invitations come from `spaces-web`.

use budget_core::Budget;
use budget_core::storage::{create_document, file_name_for, latest_revision, parse_document, serialize_document};
use leptos::prelude::*;
use leptos::task::spawn_local;
use spaces_core::links::DeviceAccess;
use spaces_web::components::gate::Opened;
use spaces_web::components::switcher::SpaceSwitcher;
use spaces_web::components::workspace::{invite_section, leave_section, sync_bar, version_list};
use spaces_web::editor::SpaceEditor;
use spaces_web::store::Store;

use super::workspace::{inputs_tab, overview_tab};
use crate::browser::{confirm, describe_js_error, now_iso};
use crate::draft::BudgetDraft;
use crate::file_access::{deliver_file, read_chosen_file};

#[derive(Clone, Copy, PartialEq, Eq)]
enum Tab {
    Overview,
    Inputs,
    More,
}

const TABS: [(Tab, &str); 3] = [(Tab::Overview, "Übersicht"), (Tab::Inputs, "Eingaben"), (Tab::More, "Mehr")];

/// The token the store was opened with, for invitations.
fn open_token(store: &Store) -> String {
    match store {
        Store::Github { token } => token.clone(),
        Store::Browser => "dev".into(),
    }
}

/// The current state as a budget file, like the ones the local mode opens and saves.
fn download_copy(name: String, budget: Budget) {
    let document = create_document(&name, budget, "Kopie aus gemeinsamem Budget", &now_iso());
    spawn_local(async move {
        let _ = deliver_file(&file_name_for(&document), &serialize_document(&document)).await;
    });
}

#[component]
fn FileCopy(name: String, editor: SpaceEditor<Budget>) -> impl IntoView {
    let error = RwSignal::new(None::<String>);
    let download = {
        let name = name.clone();
        move |_| download_copy(name.clone(), editor.draft.get_untracked())
    };
    let chosen = move |ev: leptos::ev::Event| {
        let input: web_sys::HtmlInputElement = event_target(&ev);
        let file = input.files().and_then(|files| files.get(0));
        input.set_value("");
        let Some(file) = file else { return };
        let name = name.clone();
        spawn_local(async move {
            let content = match read_chosen_file(file).await {
                Ok(opened) => opened.content,
                Err(js) => {
                    error.set(Some(format!("Die Datei konnte nicht gelesen werden: {}", describe_js_error(&js))));
                    return;
                }
            };
            match parse_document(&content) {
                Ok(document) => {
                    let question = format!(
                        "«{}» übernehmen? Es ersetzt den aktuellen Stand von «{name}» für alle. \
                         Der bisherige Stand bleibt unter «Versionen» erhalten.",
                        document.name
                    );
                    if confirm(&question) {
                        error.set(None);
                        editor.replace(latest_revision(&document).budget.clone());
                    }
                }
                Err(invalid) => error.set(Some(format!("Die Datei ist ungültig: {invalid}"))),
            }
        });
    };
    view! {
        <div class="stack">
            <h2>"Datei"</h2>
            <p class="muted">
                "Lädt das Budget als unverschlüsselte Budget-Datei herunter. Sie lässt sich auf der Startseite "
                "als eigenes Budget öffnen. Umgekehrt übernimmt «Datei übernehmen» ein Budget aus einer Datei hierher."
            </p>
            <div class="button-row">
                <button type="button" class="button" on:click=download>"Als Datei herunterladen"</button>
                <label class="button button--ghost file-button">
                    "Datei übernehmen …"
                    <input type="file" accept="application/json,.json" class="visually-hidden" on:change=chosen />
                </label>
            </div>
            {move || error.get().map(|message| view! { <p class="banner banner--error" role="alert">{message}</p> })}
        </div>
    }
}

#[component]
pub fn SharedWorkspace(
    opened: Opened<Budget>,
    #[prop(into)] on_leave: Callback<()>,
    #[prop(into)] on_home: Callback<()>,
) -> impl IntoView {
    let Opened { store, entry, space, synced } = opened;
    let access = DeviceAccess { space_id: space.id.clone(), token: open_token(&store) };
    let name = entry.label;
    let fallback = synced.document.clone();
    let starts_empty = synced.document.incomes.is_empty();
    let editor = SpaceEditor::new(store, space, synced);
    let inputs =
        BudgetDraft::new(editor.draft, editor.validation, fallback, Some(Callback::new(move |()| editor.step_done())));
    let tab = RwSignal::new(if starts_empty { Tab::Inputs } else { Tab::Overview });
    let has_issues = move || inputs.issues.with(|i| !i.is_empty());

    let content = move || match tab.get() {
        Tab::Overview => overview_tab(inputs).into_any(),
        Tab::Inputs => inputs_tab(inputs).into_any(),
        Tab::More => view! {
            <section class="card stack">
                {invite_section(access.clone())}
                <FileCopy name=name.clone() editor />
                {leave_section(name.clone(), on_leave)}
            </section>
            {version_list(editor)}
        }
        .into_any(),
    };

    view! {
        <main class="app">
            <header class="header">
                <div class="header__title">
                    <button type="button" class="button button--ghost" on:click=move |_| on_home.run(())>"← Start"</button>
                    <h1 class="header__switcher"><SpaceSwitcher /></h1>
                </div>
                <nav class="tabs" role="tablist">
                    {TABS.into_iter().map(|(id, label)| view! {
                        <button type="button" role="tab" aria-selected=move || (tab.get() == id).to_string()
                            class="tab" class:tab--active=move || tab.get() == id on:click=move |_| tab.set(id)>
                            {label}
                        </button>
                    }).collect_view()}
                </nav>
            </header>
            {sync_bar(editor)}
            <Show when=has_issues>
                <p class="banner" role="status">
                    "Eingaben ungültig – gespeichert wird erst, wenn alles stimmt. Angezeigt werden die Zahlen des letzten gültigen Stands."
                </p>
            </Show>
            {content}
        </main>
    }
}
