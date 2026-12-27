//! An online plan (an encrypted space): the plan's views, and in the settings
//! invitation, name, wizard, file copy and import, logout and versions.
//! Saving, versions and invitations come from `spaces-web`.

use finanzapp_core::storage::{create_document, file_name_for, latest_revision, parse_document, serialize_document};
use finanzapp_core::{FinancialPlan, is_blank};
use leptos::prelude::*;
use leptos::task::spawn_local;
use spaces_core::lang::tr;
use spaces_core::trf;
use spaces_web::components::account_pages::close_settings;
use spaces_web::components::app_menu::AppMenu;
use spaces_web::components::gate::Opened;
use spaces_web::components::workspace::{offer_space_settings, option_row, sync_notices, sync_status};
use spaces_web::editor::SpaceEditor;

use super::wizard::NewClientWizard;
use super::workspace::{PlanView, follow_field_requests, plan_tabs, plan_view};
use crate::browser::{confirm, describe_js_error, now_iso};
use crate::draft::PlanDraft;
use spaces_web::file_access::{deliver_file, read_chosen_file};
use spaces_web::tabs::{slide_marker, tab_face};

#[derive(Clone, Copy, PartialEq, Eq)]
enum Tab {
    Plan(PlanView),
}

/// The current state as a plan file, like the ones opened from this device.
fn download_copy(name: String, plan: FinancialPlan) {
    let document = create_document(
        &name,
        plan,
        tr("Kopie des Online-Finanzplans", "Copy of the online financial plan"),
        &now_iso(),
    );
    spawn_local(async move {
        let _ = deliver_file(&file_name_for(&document), &serialize_document(&document)).await;
    });
}

/// Reads a chosen plan file and, after asking, makes it the current state.
fn take_over_file(
    editor: SpaceEditor<FinancialPlan>,
    error: RwSignal<Option<String>>,
) -> impl Fn(leptos::ev::Event) + Copy {
    move |ev: leptos::ev::Event| {
        let input: web_sys::HtmlInputElement = event_target(&ev);
        let file = input.files().and_then(|files| files.get(0));
        input.set_value("");
        let Some(file) = file else { return };
        let name = editor.name.get_untracked();
        spawn_local(async move {
            let opened = match read_chosen_file(file).await {
                Ok(opened) => opened,
                Err(js) => {
                    error.set(Some(trf!(
                        "Die Datei konnte nicht gelesen werden: {}",
                        "The file could not be read: {}",
                        describe_js_error(&js)
                    )));
                    return;
                }
            };
            match parse_document(&opened.content, &opened.file_name, &now_iso()) {
                Ok(document) => {
                    let question = trf!(
                        "«{}» übernehmen? Es ersetzt den aktuellen Stand von «{name}» für alle. \
                         Willst du den bisherigen behalten, lade zuerst eine Kopie herunter.",
                        "Take over “{}”? It replaces the current state of “{name}” for everyone. If you want to keep the current one, download a copy first.",
                        document.name
                    );
                    if confirm(&question) {
                        error.set(None);
                        editor.replace(latest_revision(&document).plan.clone());
                    }
                }
                Err(invalid) => {
                    error.set(Some(trf!("Die Datei ist ungültig: {invalid}", "The file is not valid: {invalid}")))
                }
            }
        });
    }
}

#[component]
fn FileCopy(editor: SpaceEditor<FinancialPlan>) -> impl IntoView {
    let error = RwSignal::new(None::<String>);
    let download = move |_| download_copy(editor.name.get_untracked(), editor.draft.get_untracked());
    let chosen = take_over_file(editor, error);
    option_row(
        tr("Datei", "File"),
        tr(
            "Lädt den Finanzplan als unverschlüsselte Datei herunter. Sie lässt sich öffnen, wenn die App unter «Konto» auf «Lokal» steht. Umgekehrt übernimmt «Datei übernehmen» einen Plan aus einer Datei hierher.",
            "Downloads the financial plan as an unencrypted file. It can be opened when the app is set to “Local” under “Account”. The other way round, “Take over file” brings a plan from a file here.",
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
    opened: Opened<FinancialPlan>,
    #[prop(into)] on_leave: Callback<()>,
    #[prop(into)] on_home: Callback<()>,
) -> impl IntoView {
    let editor = opened.editor();
    let plan = PlanDraft::new(editor.draft, opened.synced.document.clone());
    let is_empty = move || editor.draft.with(is_blank);
    let tab = RwSignal::new(Tab::Plan(if is_empty() { PlanView::Inputs } else { PlanView::Overview }));
    follow_field_requests(plan, move |view| {
        // Setting the same tab again would build it anew and close what is being edited.
        if tab.get_untracked() != Tab::Plan(view) {
            tab.set(Tab::Plan(view));
        }
    });
    let wizard = RwSignal::new(false);
    let import_error = RwSignal::new(None::<String>);
    let take_over = take_over_file(editor, import_error);

    let finish_wizard = move |(name, new_plan): (String, FinancialPlan)| {
        let name = name.trim().to_owned();
        if !name.is_empty() && name != editor.name.get_untracked() {
            editor.rename(&name);
        }
        editor.replace(new_plan);
        wizard.set(false);
        tab.set(Tab::Plan(PlanView::Overview));
    };
    let start_wizard = move || {
        if is_empty()
            || confirm(tr(
                "Den Assistenten neu durchlaufen? Das Ergebnis ersetzt den aktuellen Stand für alle; \
                 lade zuerst eine Kopie herunter, wenn du den bisherigen behalten willst.",
                "Go through the assistant again? The result replaces the current state for everyone; download a copy first if you want to keep it.",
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
        is_empty().then(|| {
            view! {
                <section class="card stack">
                    <h2>{tr("Wie willst du anfangen?", "How do you want to start?")}</h2>
                    <p class="muted">
                        {tr("Der Assistent fragt alles Schritt für Schritt ab, ob du noch arbeitest oder schon pensioniert bist. ", "The assistant asks everything step by step, whether you are still working or already retired. ")}
                        {tr("Oder übernimm einen Plan, den du als Datei auf dem Gerät hast.", "Or take over a plan you have as a file on this device.")}
                    </p>
                    <div class="button-row">
                        <button type="button" class="button button--primary" on:click=move |_| start_wizard()>{tr("Assistent starten", "Start assistant")}</button>
                        <label class="button button--ghost file-button">
                            {tr("Datei übernehmen …", "Take over file …")}
                            <input type="file" accept="application/json,.json" class="visually-hidden" on:change=take_over />
                        </label>
                    </div>
                    {move || import_error.get().map(|m| view! { <p class="banner banner--error" role="alert">{m}</p> })}
                </section>
            }
        })
    };

    // A new tab fades in.
    let content = move || {
        let view = match tab.get() {
            Tab::Plan(view) => plan_view(plan, view),
        };
        view! { <div class="tab-panel">{view}</div> }
    };

    let workspace = move || {
        let tab_row = NodeRef::<leptos::html::Nav>::new();
        slide_marker(move || tab_row.get().map(Into::into), move || tab.track());
        view! {
            <main class="app">
                <header class="header">
                    <div class="header__title">
                        <AppMenu on_start=on_home />
                        <span class="header__status">{sync_status(editor)}</span>
                    </div>
                    <nav class="tabs" role="tablist" node_ref=tab_row>
                        {plan_tabs().into_iter().map(|(v, label)| (Tab::Plan(v), label))
                            .map(|(id, label)| view! {
                                <button type="button" role="tab" aria-selected=move || (tab.get() == id).to_string()
                                    class="tab" class:tab--active=move || tab.get() == id on:click=move |_| tab.set(id)>
                                    {tab_face(label)}
                                </button>
                            }).collect_view()}
                    </nav>
                </header>
                {sync_notices(editor)}
                {empty_card}
                {content}
            </main>
        }
    };
    move || {
        if wizard.get() {
            view! {
                <NewClientWizard initial_name=editor.name.get_untracked()
                    on_cancel=move |_| wizard.set(false) on_finish=finish_wizard />
            }
            .into_any()
        } else {
            workspace().into_any()
        }
    }
}
