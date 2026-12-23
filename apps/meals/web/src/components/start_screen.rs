//! Entry point with both modes: online, an encrypted household plan in the
//! data repository (cards from `spaces-web`), or a plan in a file on this device.

use leptos::prelude::*;
use leptos::task::spawn_local;
use mahlzeiten_core::storage::Error;
use mahlzeiten_core::storage::plan_document::{OpenedPlan, latest_revision, read_plan_file};
use mahlzeiten_core::{MealPlan, create_empty_plan, create_example_plan};
use spaces_core::AppMode;
use spaces_web::components::app_menu::AppMenu;
use spaces_web::components::gate::Starter;
use spaces_web::components::start::{AccountCorner, online_cards};
use spaces_web::mode::{ModeNote, SignedOutNote, use_mode};
use spaces_web::state::Spaces;
use wasm_bindgen::JsCast;

use crate::browser::{confirm, describe_js_error, format_date_time, now_iso};
use crate::doc_editor::Session;
use crate::file_access::{OpenedFile, can_overwrite_files, pick_file_to_open, read_chosen_file};
use crate::photos::cache_photos;
use crate::working_copy::{WorkingCopy, clear_working_copy};

fn describe_error(error: &Error) -> String {
    match error {
        Error::InvalidDocument(issues) => format!(
            "Die Datei ist ungültig: {}",
            issues
                .iter()
                .take(3)
                .map(|i| format!("{}: {}", if i.path.is_empty() { "Datei" } else { &i.path }, i.message))
                .collect::<Vec<_>>()
                .join("; ")
        ),
        other => format!("Die Datei konnte nicht geöffnet werden: {other}"),
    }
}

/// A plan file of the local mode, or a copy downloaded from either mode, which becomes a new local plan.
#[component]
fn OpenFileCard(#[prop(into)] on_start: Callback<Session, ()>) -> impl IntoView {
    let error = RwSignal::new(None::<String>);
    let open = move |opened: OpenedFile| {
        error.set(None);
        match read_plan_file(&opened.content, &opened.file_name, &now_iso()) {
            Err(e) => error.set(Some(describe_error(&e))),
            Ok(plan) => spawn_local(async move {
                let session = match plan {
                    OpenedPlan::Copy(document) => {
                        cache_photos(document.photos.as_ref()).await;
                        let file_name = format!("{}.json", document.name);
                        Session { document, target: None, file_name, saved_to_file: false, draft: None }
                    }
                    OpenedPlan::Document(document) => {
                        // The photos go to this device's photo store until the file is saved again.
                        cache_photos(document.photos.as_ref()).await;
                        Session {
                            document,
                            target: opened.target,
                            file_name: opened.file_name,
                            saved_to_file: true,
                            draft: None,
                        }
                    }
                };
                on_start.run(session);
            }),
        }
    };
    let handle = move |result: Result<Option<OpenedFile>, wasm_bindgen::JsValue>| match result {
        Ok(Some(opened)) => open(opened),
        Ok(None) => {}
        Err(e) => error.set(Some(format!("Die Datei konnte nicht geöffnet werden: {}", describe_js_error(&e)))),
    };
    let pick = move |_| spawn_local(async move { handle(pick_file_to_open().await) });
    let chosen = move |ev: leptos::ev::Event| {
        let Some(input) = ev.target().and_then(|t| t.dyn_into::<web_sys::HtmlInputElement>().ok()) else { return };
        let file = input.files().and_then(|f| f.get(0));
        input.set_value("");
        if let Some(file) = file {
            spawn_local(async move { handle(read_chosen_file(file).await.map(Some)) });
        }
    };
    view! {
        <section class="card start-card">
            <h2>"Plan-Datei öffnen"</h2>
            <p class="muted">"Eure Plan-Datei (JSON) oder eine heruntergeladene Kopie. Die Datei verlässt dein Gerät nicht."</p>
            {if can_overwrite_files() {
                view! { <button type="button" class="button button--primary" on:click=pick>"Datei wählen …"</button> }.into_any()
            } else {
                view! {
                    <label class="button button--primary file-button">
                        "Datei wählen …"
                        <input type="file" accept="application/json,.json" class="visually-hidden" on:change=chosen />
                    </label>
                }
                .into_any()
            }}
            {move || error.get().map(|e| view! { <p class="banner banner--error" role="alert">{e}</p> })}
        </section>
    }
}

#[component]
fn NewPlanCard(#[prop(into)] on_create: Callback<(String, MealPlan)>) -> impl IntoView {
    let name = RwSignal::new(String::new());
    let has_name = move || !name.with(|n| n.trim().is_empty());
    let with_examples = move |ev: leptos::ev::SubmitEvent| {
        ev.prevent_default();
        on_create.run((name.get_untracked().trim().to_owned(), create_example_plan()));
    };
    view! {
        <form class="card start-card" on:submit=with_examples>
            <h2>"Neuer Plan als Datei"</h2>
            <p class="muted">"Beim ersten Speichern legst du die Datei an."</p>
            <label class="field">
                <span class="field__label">"Name"</span>
                <input placeholder="z. B. Unser Essen" maxlength="100"
                    prop:value=move || name.get() on:input=move |ev| name.set(event_target_value(&ev)) />
            </label>
            <div class="button-row">
                <button type="submit" class="button button--primary" disabled=move || !has_name()>"Mit Beispielgerichten"</button>
                <button type="button" class="button button--ghost" disabled=move || !has_name()
                    on:click=move |_| on_create.run((name.get_untracked().trim().to_owned(), create_empty_plan()))>
                    "Leer anlegen"
                </button>
            </div>
        </form>
    }
}

#[component]
fn ResumeCard(
    working_copy: WorkingCopy,
    #[prop(into)] on_start: Callback<Session, ()>,
    #[prop(into)] on_discard: Callback<()>,
) -> impl IntoView {
    let latest = latest_revision(&working_copy.document).clone();
    let unsaved = !working_copy.saved_to_file || working_copy.draft != latest.plan;
    let name = working_copy.document.name.clone();
    let file_name = working_copy.file_name.clone();
    let copy = StoredValue::new(working_copy);
    let discard = {
        let name = name.clone();
        move |_| {
            if unsaved && !confirm(&format!("Ungespeicherte Änderungen an «{name}» verwerfen?")) {
                return;
            }
            clear_working_copy();
            on_discard.run(());
        }
    };
    let resume = move |_| {
        let c = copy.get_value();
        on_start.run(Session {
            document: c.document,
            target: None,
            file_name: c.file_name,
            saved_to_file: c.saved_to_file,
            draft: Some(c.draft),
        });
    };
    view! {
        <section class="card start-card start-card--resume">
            <h2>"Weiterarbeiten"</h2>
            <p>
                <strong>{name}</strong>
                <span class="muted">" · Version " {latest.version} " vom " {format_date_time(&latest.saved_at)}</span>
            </p>
            {unsaved.then(|| view! { <p class="banner">"Enthält Änderungen, die noch nicht in «" {file_name} "» gespeichert sind."</p> })}
            <div class="button-row">
                <button type="button" class="button button--primary" on:click=resume>"Fortsetzen"</button>
                <button type="button" class="button button--ghost" on:click=discard>"Verwerfen"</button>
            </div>
        </section>
    }
}

/// The households this device is logged in to.
#[component]
pub fn StartScreen(
    working_copy: Option<WorkingCopy>,
    spaces: Spaces,
    starter: Starter<MealPlan>,
    #[prop(into)] on_start_local: Callback<Session, ()>,
    #[prop(into)] on_create_local: Callback<(String, MealPlan)>,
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
                    <AppMenu title=Signal::stored("Kochen".to_owned()) />
                </div>
                <AccountCorner />
            </header>
            <SignedOutNote spaces />

            <Show when=online>
                <section class="mode">
                    <div class="mode__intro">
                        <h2>"Online"</h2>
                        <p class="muted">
                            "Ein Plan pro Haushalt, auf allen Geräten und für alle im Haushalt, automatisch abgeglichen. "
                            "Verschlüsselt auf deinem Gerät – ohne euren Schlüssel kann ihn niemand lesen."
                        </p>
                    </div>
                    <div class="start-grid">{online_cards(spaces, starter, on_open_shared)}</div>
                </section>
            </Show>
            <Show when=move || with_file.get()>
                <section class="mode">
                    <div class="mode__intro">
                        <h2>"Datei auf diesem Gerät"</h2>
                        <p class="muted">
                            "Ein Plan als JSON-Datei auf deinem Gerät, ohne Konto und ohne Server – du öffnest und speicherst die Datei selbst."
                        </p>
                    </div>
                    <div class="start-grid">
                        {move || resumable.get().map(|working_copy| view! {
                            <ResumeCard working_copy on_start=on_start_local on_discard=move || resumable.set(None) />
                        })}
                        <Show when=move || !online()>
                            <OpenFileCard on_start=on_start_local />
                            <NewPlanCard on_create=on_create_local />
                        </Show>
                    </div>
                </section>
            </Show>
            <ModeNote spaces mode />
        </main>
    }
}
