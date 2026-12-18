//! An online plan (an encrypted space): the plan's views, and «Mehr» with
//! invitation, name, wizard, file copy and import, logout and versions.
//! Saving, versions and invitations come from `spaces-web`.

use finanzapp_core::FinancialPlan;
use finanzapp_core::storage::{create_document, file_name_for, latest_revision, parse_document, serialize_document};
use leptos::prelude::*;
use leptos::task::spawn_local;
use spaces_core::links::DeviceAccess;
use spaces_web::components::gate::Opened;
use spaces_web::components::switcher::SpaceSwitcher;
use spaces_web::components::workspace::{
    delete_section, invite_section, leave_section, name_section, sync_notices, sync_status,
};
use spaces_web::editor::SpaceEditor;
use spaces_web::store::Store;

use super::wizard::NewClientWizard;
use super::workspace::{PLAN_TABS, PlanView, plan_view};
use crate::browser::{confirm, describe_js_error, now_iso};
use crate::draft::PlanDraft;
use crate::file_access::{deliver_file, read_chosen_file};

#[derive(Clone, Copy, PartialEq, Eq)]
enum Tab {
    Plan(PlanView),
    More,
}

/// The token the store was opened with, for invitations.
fn open_token(store: &Store) -> String {
    match store {
        Store::Github { token } => token.clone(),
        Store::Browser => "dev".into(),
    }
}

/// The current state as a plan file, like the ones opened from this device.
fn download_copy(name: String, plan: FinancialPlan) {
    let document = create_document(&name, plan, "Kopie des Online-Finanzplans", &now_iso());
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
                    error.set(Some(format!("Die Datei konnte nicht gelesen werden: {}", describe_js_error(&js))));
                    return;
                }
            };
            match parse_document(&opened.content, &opened.file_name, &now_iso()) {
                Ok(document) => {
                    let question = format!(
                        "«{}» übernehmen? Es ersetzt den aktuellen Stand von «{name}» für alle. \
                         Willst du den bisherigen behalten, lade zuerst eine Kopie herunter.",
                        document.name
                    );
                    if confirm(&question) {
                        error.set(None);
                        editor.replace(latest_revision(&document).plan.clone());
                    }
                }
                Err(invalid) => error.set(Some(format!("Die Datei ist ungültig: {invalid}"))),
            }
        });
    }
}

#[component]
fn FileCopy(editor: SpaceEditor<FinancialPlan>) -> impl IntoView {
    let error = RwSignal::new(None::<String>);
    let download = move |_| download_copy(editor.name.get_untracked(), editor.draft.get_untracked());
    let chosen = take_over_file(editor, error);
    view! {
        <div class="stack">
            <h2>"Datei"</h2>
            <p class="muted">
                "Lädt den Finanzplan als unverschlüsselte Datei herunter. Sie lässt sich auf der Startseite "
                "unter «Datei auf diesem Gerät» öffnen. Umgekehrt übernimmt «Datei übernehmen» einen Plan aus einer Datei hierher."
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
    opened: Opened<FinancialPlan>,
    #[prop(into)] on_leave: Callback<()>,
    #[prop(into)] on_home: Callback<()>,
) -> impl IntoView {
    let editor = opened.editor();
    let access = StoredValue::new(DeviceAccess { space_id: opened.space.id.clone(), token: open_token(&opened.store) });
    let plan = PlanDraft::new(editor.draft, opened.synced.document.clone());
    let is_empty = move || editor.draft.with(|p| p.assets.is_empty() && p.assumptions.monthly_net_salary == 0.0);
    let tab = RwSignal::new(Tab::Plan(if is_empty() { PlanView::Inputs } else { PlanView::Overview }));
    let has_issues = move || plan.issues.with(|i| !i.is_empty());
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
            || confirm(
                "Den Assistenten neu durchlaufen? Das Ergebnis ersetzt den aktuellen Stand für alle; \
                 lade zuerst eine Kopie herunter, wenn du den bisherigen behalten willst.",
            )
        {
            wizard.set(true);
        }
    };
    let empty_card = move || {
        is_empty().then(|| {
            view! {
                <section class="card stack">
                    <h2>"Wie willst du anfangen?"</h2>
                    <p class="muted">
                        "Der Assistent fragt Lohn, Pensionierung und Anlagen Schritt für Schritt ab. "
                        "Oder übernimm einen Plan, den du als Datei auf dem Gerät hast."
                    </p>
                    <div class="button-row">
                        <button type="button" class="button button--primary" on:click=move |_| start_wizard()>"Assistent starten"</button>
                        <label class="button button--ghost file-button">
                            "Datei übernehmen …"
                            <input type="file" accept="application/json,.json" class="visually-hidden" on:change=take_over />
                        </label>
                    </div>
                    {move || import_error.get().map(|m| view! { <p class="banner banner--error" role="alert">{m}</p> })}
                </section>
            }
        })
    };

    let content = move || {
        match tab.get() {
        Tab::Plan(view) => plan_view(plan, view),
        Tab::More => view! {
            <section class="card stack">
                {invite_section(access.get_value(), editor.name.get_untracked())}
                {name_section(editor)}
                <div class="stack">
                    <h2>"Assistent"</h2>
                    <p class="muted">"Fragt alles neu ab und ersetzt danach den aktuellen Stand."</p>
                    <div class="button-row">
                        <button type="button" class="button button--ghost" on:click=move |_| start_wizard()>"Assistent neu durchlaufen"</button>
                    </div>
                </div>
                <FileCopy editor />
                {leave_section(editor.name.get_untracked(), on_leave)}
                {delete_section(editor, on_leave)}
            </section>
        }
        .into_any(),
    }
    };

    let workspace = move || {
        view! {
            <main class="app">
                <header class="header">
                    <div class="header__title">
                        <button type="button" class="button button--ghost" on:click=move |_| on_home.run(())>"← Start"</button>
                        <h1 class="header__switcher"><SpaceSwitcher /></h1>
                        <span class="header__status">{sync_status(editor)}</span>
                    </div>
                    <nav class="tabs" role="tablist">
                        {PLAN_TABS.into_iter().map(|(v, label)| (Tab::Plan(v), label))
                            .chain([(Tab::More, "Mehr")])
                            .map(|(id, label)| view! {
                                <button type="button" role="tab" aria-selected=move || (tab.get() == id).to_string()
                                    class="tab" class:tab--active=move || tab.get() == id on:click=move |_| tab.set(id)>
                                    {label}
                                </button>
                            }).collect_view()}
                    </nav>
                </header>
                {sync_notices(editor)}
                <Show when=has_issues>
                    <p class="banner" role="status">
                        "Eingaben ungültig – gespeichert wird erst, wenn alles stimmt. Angezeigt werden die Zahlen des letzten gültigen Stands."
                    </p>
                </Show>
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
