//! Entry point: open a client's file, create a new client or resume unsaved work.

use finanzapp_core::storage::{InvalidDocument, latest_revision, parse_document};
use finanzapp_core::{FinancialPlan, create_empty_plan};
use leptos::prelude::*;
use leptos::task::spawn_local;
use wasm_bindgen::JsValue;

use spaces_core::AppMode;
use spaces_web::components::app_menu::AppMenu;
use spaces_web::components::gate::Starter;
use spaces_web::components::start::{AccountCorner, online_cards};
use spaces_web::mode::{ModeNote, SignedOutNote, use_mode};
use spaces_web::state::Spaces;

use crate::browser::{confirm, describe_js_error, format_date_time, now_iso, today};
use crate::editor::Session;
use spaces_web::file_access::{OpenedFile, can_overwrite_files, pick_file_to_open, read_chosen_file};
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
        Ok(Some(opened)) => match parse_document(&opened.content, &opened.file_name, &now_iso()) {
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
            <h2>"Datei öffnen"</h2>
            <p class="muted">"Öffne eine Finanzplan-Datei (JSON) von deinem Gerät. Die Datei verlässt dein Gerät nicht."</p>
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
fn NewClientCard(
    on_create_empty: Callback<(String, FinancialPlan)>,
    on_start_wizard: Callback<String>,
) -> impl IntoView {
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
            <h2>"Neuer Plan als Datei"</h2>
            <p class="muted">"Der Assistent fragt Schritt für Schritt alle Angaben ab. Beim ersten Speichern legst du die Datei an."</p>
            <label class="field">
                <span class="field__label">"Name"</span>
                <input placeholder="z. B. Anna" maxlength="100" prop:value=move || name.get()
                    on:input=move |ev| name.set(event_target_value(&ev)) />
            </label>
            <div class="button-row">
                <button type="submit" class="button button--primary" disabled=move || !has_name()>"Mit Assistent starten"</button>
                <button type="button" class="button button--ghost" disabled=move || !has_name()
                    on:click=move |_| on_create_empty.run((name.get_untracked().trim().to_owned(), create_empty_plan(today().year)))>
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
    let unsaved = !saved_to_file || draft != latest.plan;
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
    #[prop(into)] on_create_empty: Callback<(String, FinancialPlan)>,
    #[prop(into)] on_start_wizard: Callback<String>,
    spaces: Spaces,
    starter: Starter<FinancialPlan>,
    #[prop(into)] on_open_shared: Callback<String>,
) -> impl IntoView {
    let resumable = RwSignal::new(working_copy);
    let mode = use_mode(spaces);
    let online = move || mode.get() == AppMode::Online;
    // Unfinished work in a file stays within reach, also when the app works online.
    let with_file = Memo::new(move |_| !online() || resumable.with(Option::is_some));
    view! {
        <main class="app">
            <header class="header">
                <div class="header__title">
                    <AppMenu title=Signal::stored("Finanzen".to_owned()) />
                </div>
                <AccountCorner />
            </header>
            <SignedOutNote spaces />
            <Show when=online>
                <h2 class="start-heading">"Online"</h2>
                <p class="muted start-intro">
                    "Verschlüsselt gespeichert und auf allen deinen Geräten – für dich allein oder mit anderen geteilt. "
                    "Ohne den Schlüssel in deinem Konto kann ihn niemand lesen."
                </p>
                <div class="start-grid">{online_cards(spaces, starter, on_open_shared)}</div>
            </Show>
            <Show when=move || with_file.get()>
                <h2 class="start-heading">"Datei auf diesem Gerät"</h2>
                <p class="muted start-intro">
                    "Eine JSON-Datei, die du öffnest und speicherst. Sie verlässt dein Gerät nicht; ein Zwischenstand bleibt im Browser."
                </p>
                <div class="start-grid">
                    {move || resumable.get().map(|working_copy| view! {
                        <ResumeCard working_copy on_start on_discard=Callback::new(move |_| resumable.set(None)) />
                    })}
                    <Show when=move || !online()>
                        <OpenFileCard on_start />
                        <NewClientCard on_create_empty on_start_wizard />
                    </Show>
                </div>
            </Show>
            <ModeNote spaces mode />
            <p class="muted privacy-note">
                "Die Berechnungen sind vereinfachte Modellrechnungen auf Basis deiner Annahmen – keine Finanz-, Steuer- oder "
                "Vorsorgeberatung. Tatsächliche Renditen, Renten und Inflation können stark abweichen."
            </p>
        </main>
    }
}
