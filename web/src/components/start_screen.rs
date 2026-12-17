//! Entry point: open a budget file, create a new budget or resume unsaved work.

use budget_core::storage::{InvalidDocument, latest_revision, parse_document};
use budget_core::{Budget, create_empty_budget};
use leptos::prelude::*;
use leptos::task::spawn_local;
use wasm_bindgen::JsValue;

use spaces_core::device::KnownSpace;
use spaces_core::links::DeviceAccess;
use spaces_web::components::start::{invite_card, request_card, spaces_card};

use crate::browser::{confirm, describe_js_error, format_date_time};
use crate::editor::Session;
use crate::file_access::{OpenedFile, can_overwrite_files, pick_file_to_open, read_chosen_file};
use crate::working_copy::{WorkingCopy, clear_working_copy};

fn describe_invalid(error: &InvalidDocument) -> String {
    let issues: Vec<String> = error
        .issues
        .iter()
        .take(3)
        .map(|i| format!("{}: {}", if i.path.is_empty() { "Datei" } else { &i.path }, i.message))
        .collect();
    format!("Die Datei ist ungültig: {}", issues.join("; "))
}

#[component]
fn OpenFileCard(on_start: Callback<Session>) -> impl IntoView {
    let error = RwSignal::new(None::<String>);

    // The file handle is not thread-safe, so the result is handled right here in the task.
    let handle = move |result: Result<Option<OpenedFile>, JsValue>| match result {
        Ok(None) => {}
        Ok(Some(opened)) => match parse_document(&opened.content) {
            Ok(document) => {
                error.set(None);
                on_start.run(Session {
                    document,
                    target: opened.target,
                    file_name: opened.file_name,
                    saved_to_file: true,
                    draft: None,
                });
            }
            Err(invalid) => error.set(Some(describe_invalid(&invalid))),
        },
        Err(js) => error.set(Some(format!("Die Datei konnte nicht geöffnet werden: {}", describe_js_error(&js)))),
    };

    let picker = move |_| spawn_local(async move { handle(pick_file_to_open().await) });
    let chosen = move |ev: leptos::ev::Event| {
        let input: web_sys::HtmlInputElement = event_target(&ev);
        let file = input.files().and_then(|files| files.get(0));
        input.set_value("");
        if let Some(file) = file {
            spawn_local(async move { handle(read_chosen_file(file).await.map(Some)) });
        }
    };

    view! {
        <section class="card start-card">
            <h2>"Budget öffnen"</h2>
            <p class="muted">"Öffne deine Budget-Datei (JSON) von deinem Gerät. Die Datei verlässt dein Gerät nicht."</p>
            {if can_overwrite_files() {
                view! { <button type="button" class="button button--primary" on:click=picker>"Datei wählen …"</button> }.into_any()
            } else {
                view! {
                    <label class="button button--primary file-button">
                        "Datei wählen …"
                        <input type="file" accept="application/json,.json" class="visually-hidden" on:change=chosen />
                    </label>
                }
                .into_any()
            }}
            {move || error.get().map(|message| view! { <p class="banner banner--error" role="alert">{message}</p> })}
        </section>
    }
}

#[component]
fn NewBudgetCard(on_create_empty: Callback<(String, Budget)>, on_start_wizard: Callback<String>) -> impl IntoView {
    let name = RwSignal::new(String::new());
    let has_name = move || !name.with(|n| n.trim().is_empty());
    let start_wizard = move |ev: leptos::ev::SubmitEvent| {
        ev.prevent_default();
        if has_name() {
            on_start_wizard.run(name.get_untracked().trim().to_owned());
        }
    };

    view! {
        <form class="card start-card" on:submit=start_wizard>
            <h2>"Neues Budget"</h2>
            <p class="muted">
                "Der Assistent fragt dein Einkommen und deine Fixkosten ab und schlägt dir eine sinnvolle Aufteilung vor. "
                "Beim ersten Speichern legst du die Datei an."
            </p>
            <label class="field">
                <span class="field__label">"Name"</span>
                <input placeholder="z. B. Budget 2027" maxlength="100" prop:value=move || name.get()
                    on:input=move |ev| name.set(event_target_value(&ev)) />
            </label>
            <div class="button-row">
                <button type="submit" class="button button--primary" disabled=move || !has_name()>"Mit Assistent starten"</button>
                <button type="button" class="button button--ghost" disabled=move || !has_name()
                    on:click=move |_| on_create_empty.run((name.get_untracked().trim().to_owned(), create_empty_budget()))>
                    "Leer anlegen"
                </button>
            </div>
        </form>
    }
}

#[component]
fn ResumeCard(working_copy: WorkingCopy, on_start: Callback<Session>, on_discard: Callback<()>) -> impl IntoView {
    let WorkingCopy { document, draft, file_name, saved_to_file } = working_copy;
    let latest = latest_revision(&document).clone();
    let unsaved = !saved_to_file || draft != latest.budget;
    let name = document.name.clone();
    let session = Session { document, target: None, file_name: file_name.clone(), saved_to_file, draft: Some(draft) };

    let discard = move |_| {
        if unsaved && !confirm(&format!("Ungespeicherte Änderungen an «{name}» verwerfen?")) {
            return;
        }
        clear_working_copy();
        on_discard.run(());
    };

    view! {
        <section class="card start-card start-card--resume">
            <h2>"Weiterarbeiten"</h2>
            <p>
                <strong>{session.document.name.clone()}</strong>
                <span class="muted">" · Version " {latest.version} " vom " {format_date_time(&latest.saved_at)}</span>
            </p>
            {unsaved.then(|| view! { <p class="banner">"Enthält Änderungen, die noch nicht in «" {file_name} "» gespeichert sind."</p> })}
            <div class="button-row">
                <button type="button" class="button button--primary" on:click=move |_| on_start.run(session.clone())>"Fortsetzen"</button>
                <button type="button" class="button button--ghost" on:click=discard>"Verwerfen"</button>
            </div>
        </section>
    }
}

#[component]
pub fn StartScreen(
    working_copy: Option<WorkingCopy>,
    #[prop(into)] on_start: Callback<Session>,
    #[prop(into)] on_create_empty: Callback<(String, Budget)>,
    #[prop(into)] on_start_wizard: Callback<String>,
    spaces: Vec<KnownSpace>,
    #[prop(into)] on_open_shared: Callback<String>,
    #[prop(into)] on_join: Callback<DeviceAccess>,
) -> impl IntoView {
    let resumable = RwSignal::new(working_copy);
    let has_spaces = !spaces.is_empty();
    view! {
        <main class="app">
            <header class="header"><h1>"Budget"</h1></header>
            <h2 class="start-heading">"Eigene Datei"</h2>
            <div class="start-grid">
                {move || resumable.get().map(|working_copy| view! {
                    <ResumeCard working_copy on_start on_discard=Callback::new(move |_| resumable.set(None)) />
                })}
                <OpenFileCard on_start />
                <NewBudgetCard on_create_empty on_start_wizard />
            </div>
            <p class="muted privacy-note">
                "Eine eigene Datei bleibt auf deinem Gerät: in der JSON-Datei, die du öffnest und speicherst, "
                "und als Zwischenstand im Speicher dieses Browsers."
            </p>
            <h2 class="start-heading">"Gemeinsames Budget"</h2>
            <div class="start-grid">
                {spaces_card(spaces, on_open_shared)}
                {invite_card(has_spaces, on_join)}
                {request_card()}
            </div>
            <p class="muted privacy-note">
                "Ein gemeinsames Budget ist für dich allein oder für mehrere Personen. Es wird auf deinem Gerät mit eurer "
                "Passphrase verschlüsselt und so auf GitHub gespeichert; ohne Passphrase kann es niemand lesen. "
                "Änderungen werden automatisch gespeichert und auf allen Geräten abgeglichen."
            </p>
        </main>
    }
}
