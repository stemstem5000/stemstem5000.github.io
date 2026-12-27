//! An online budget (an encrypted space): overview, inputs, and in the settings
//! invitation, file copy, import, logout and versions. Saving, versions and
//! invitations come from `spaces-web`.

use budget_core::Budget;
use budget_core::storage::{create_document, file_name_for, latest_revision, parse_document, serialize_document};
use leptos::prelude::*;
use spaces_core::lang::tr;
use spaces_core::trf;
use spaces_web::tabs::{slide_marker, tab_face};

use super::wizard::BudgetWizard;
use leptos::task::spawn_local;
use spaces_web::components::account_pages::close_settings;
use spaces_web::components::app_menu::AppMenu;
use spaces_web::components::gate::Opened;
use spaces_web::components::workspace::{offer_space_settings, option_row, sync_notices, sync_status};
use spaces_web::editor::SpaceEditor;

use super::workspace::{inputs_tab, overview_tab};
use crate::browser::{confirm, describe_js_error, now_iso};
use crate::draft::BudgetDraft;
use spaces_web::file_access::{deliver_file, read_chosen_file};

#[derive(Clone, Copy, PartialEq, Eq)]
enum Tab {
    Overview,
    Inputs,
}

fn tabs() -> [(Tab, &'static str); 2] {
    [(Tab::Overview, tr("Übersicht", "Overview")), (Tab::Inputs, tr("Plan", "Plan"))]
}

/// The current state as a budget file, like the ones the local mode opens and saves.
fn download_copy(name: String, budget: Budget) {
    let document =
        create_document(&name, budget, tr("Kopie aus gemeinsamem Budget", "Copy of a shared budget"), &now_iso());
    spawn_local(async move {
        let _ = deliver_file(&file_name_for(&document), &serialize_document(&document)).await;
    });
}

/// Reads a chosen budget file and, after asking, makes it the current state.
fn take_over_file(editor: SpaceEditor<Budget>, error: RwSignal<Option<String>>) -> impl Fn(leptos::ev::Event) + Copy {
    move |ev: leptos::ev::Event| {
        let input: web_sys::HtmlInputElement = event_target(&ev);
        let file = input.files().and_then(|files| files.get(0));
        input.set_value("");
        let Some(file) = file else { return };
        let name = editor.name.get_untracked();
        spawn_local(async move {
            let content = match read_chosen_file(file).await {
                Ok(opened) => opened.content,
                Err(js) => {
                    error.set(Some(trf!(
                        "Die Datei konnte nicht gelesen werden: {}",
                        "The file could not be read: {}",
                        describe_js_error(&js)
                    )));
                    return;
                }
            };
            match parse_document(&content) {
                Ok(document) => {
                    let question = trf!(
                        "«{}» übernehmen? Es ersetzt den aktuellen Stand von «{name}» für alle. \
                         Willst du den bisherigen behalten, lade zuerst eine Kopie herunter.",
                        "Take over “{}”? It replaces the current state of “{name}” for everyone. If you want to keep the previous one, download a copy first.",
                        document.name
                    );
                    if confirm(&question) {
                        error.set(None);
                        editor.replace(latest_revision(&document).budget.clone());
                    }
                }
                Err(invalid) => {
                    error.set(Some(trf!("Die Datei ist ungültig: {invalid}", "The file is invalid: {invalid}")))
                }
            }
        });
    }
}

#[component]
fn FileCopy(editor: SpaceEditor<Budget>) -> impl IntoView {
    let error = RwSignal::new(None::<String>);
    let download = move |_| download_copy(editor.name.get_untracked(), editor.draft.get_untracked());
    let chosen = take_over_file(editor, error);
    option_row(
        tr("Datei", "File"),
        tr(
            "Lädt das Budget als unverschlüsselte Budget-Datei herunter. Sie lässt sich öffnen, wenn die App unter «Konto» auf «Lokal» steht. Umgekehrt übernimmt «Datei übernehmen» ein Budget aus einer Datei hierher.",
            "Downloads the budget as an unencrypted budget file. It can be opened when the app is set to “Local” under “Account”. The other way round, “Take over file” brings a budget from a file in here.",
        ),
        view! {
            <button type="button" class="button" on:click=download>{tr("Als Datei herunterladen", "Download as file")}</button>
            <label class="button button--ghost file-button">
                {tr("Datei übernehmen …", "Take over file …")}
                <input type="file" accept="application/json,.json" class="visually-hidden" on:change=chosen />
            </label>
            {move || error.get().map(|message| view! { <p class="banner banner--error" role="alert">{message}</p> })}
        },
    )
}

#[component]
pub fn SharedWorkspace(
    opened: Opened<Budget>,
    #[prop(into)] on_leave: Callback<()>,
    #[prop(into)] on_home: Callback<()>,
) -> impl IntoView {
    let editor = opened.editor();
    let fallback = opened.synced.document.clone();
    let starts_empty = fallback.incomes.is_empty();
    let inputs = BudgetDraft::new(editor.draft, editor.validation, fallback);
    let tab = RwSignal::new(if starts_empty { Tab::Inputs } else { Tab::Overview });
    let has_issues = move || inputs.issues.with(|i| !i.is_empty());
    let wizard = RwSignal::new(false);
    let is_empty = move || editor.draft.with(|b| b.incomes.is_empty() && b.categories.is_empty());
    let import_error = RwSignal::new(None::<String>);
    let take_over = take_over_file(editor, import_error);
    let finish_wizard = move |(name, budget): (String, Budget)| {
        let name = name.trim().to_owned();
        if !name.is_empty() && name != editor.name.get_untracked() {
            editor.rename(&name);
        }
        editor.replace(budget);
        wizard.set(false);
        tab.set(Tab::Overview);
    };
    let start_wizard = move || {
        if is_empty()
            || confirm(tr(
                "Den Assistenten neu durchlaufen? Das Ergebnis ersetzt den aktuellen Stand für alle; lade zuerst eine Kopie herunter, wenn du den bisherigen behalten willst.",
                "Go through the assistant again? The result replaces the current state for everyone; download a copy first if you want to keep the previous one.",
            ))
        {
            wizard.set(true);
        }
    };
    // In the settings: the wizard shows in the app, once it was agreed to.
    let restart_wizard = move || {
        start_wizard();
        if wizard.get_untracked() {
            close_settings();
        }
    };
    offer_space_settings(editor, on_leave, move || {
        view! {
        {option_row(tr("Assistent", "Assistant"), tr("Fragt alles neu ab und ersetzt danach den aktuellen Stand.", "Asks everything again and then replaces the current state."), view! {
            <button type="button" class="button button--ghost" on:click=move |_| restart_wizard()>{tr("Assistent neu durchlaufen", "Restart assistant")}</button>
        })}
        <FileCopy editor />
    }.into_any()
    });
    let empty_card = move || {
        is_empty().then(|| view! {
            <section class="card stack">
                <h2>{tr("Wie willst du anfangen?", "How do you want to start?")}</h2>
                <p class="muted">
                    {tr("Der Assistent fragt Einkommen, Fixkosten und Sparziele ab und schlägt ein Budget vor. ", "The assistant asks about income, fixed costs and savings goals and suggests a budget. ")}
                    {tr("Oder übernimm ein Budget, das du als Datei auf dem Gerät hast.", "Or take over a budget you have as a file on this device.")}
                </p>
                <div class="button-row">
                    <button type="button" class="button" on:click=move |_| start_wizard()>{tr("Assistent starten", "Start assistant")}</button>
                    <label class="button button--ghost file-button">
                        {tr("Datei übernehmen …", "Take over file …")}
                        <input type="file" accept="application/json,.json" class="visually-hidden" on:change=take_over />
                    </label>
                </div>
                {move || import_error.get().map(|m| view! { <p class="banner banner--error" role="alert">{m}</p> })}
            </section>
        })
    };

    // The marker slides to the chosen tab; a new tab fades in.
    let tab_row = NodeRef::<leptos::html::Nav>::new();
    slide_marker(move || tab_row.get().map(Into::into), move || tab.track());
    let content = move || match tab.get() {
        Tab::Overview => overview_tab(inputs).into_any(),
        Tab::Inputs => inputs_tab(inputs).into_any(),
    };

    let workspace = move || {
        view! {
            <main class="app">
                <header class="header">
                    <div class="header__title">
                        <AppMenu on_start=on_home />
                        <span class="header__status">{sync_status(editor)}</span>
                    </div>
                    <nav class="tabs" role="tablist" node_ref=tab_row>
                        {tabs().into_iter().map(|(id, label)| view! {
                            <button type="button" role="tab" aria-selected=move || (tab.get() == id).to_string()
                                class="tab" class:tab--active=move || tab.get() == id on:click=move |_| tab.set(id)>
                                {tab_face(label)}
                            </button>
                        }).collect_view()}
                    </nav>
                </header>
                {sync_notices(editor)}
                <Show when=has_issues>
                    <p class="banner" role="status">
                        {tr("Eingaben ungültig – gespeichert wird erst, wenn alles stimmt. Angezeigt werden die Zahlen des letzten gültigen Stands.", "Invalid input – it is only saved once everything is correct. The numbers shown are from the last valid state.")}
                    </p>
                </Show>
                {empty_card}
                {move || view! { <div class="tab-panel">{content()}</div> }}
            </main>
        }
    };
    move || {
        if wizard.get() {
            view! {
                <BudgetWizard initial_name=editor.name.get_untracked()
                    on_cancel=move |_| wizard.set(false) on_finish=finish_wizard />
            }
            .into_any()
        } else {
            workspace().into_any()
        }
    }
}
