//! Entry point with both modes: online, an encrypted shopping list in the
//! data repository (cards from `spaces-web`), or a shopping list in a file on this device.

use einkaufen_core::storage::Error;
use einkaufen_core::storage::document::{OpenedList, latest_revision, read_list_file};
use einkaufen_core::{ShoppingList, create_empty_list};
use leptos::prelude::*;
use leptos::task::spawn_local;
use spaces_core::AppMode;
use spaces_core::lang::tr;
use spaces_core::trf;
use spaces_web::components::app_menu::AppMenu;
use spaces_web::components::gate::Starter;
use spaces_web::components::start::{AccountCorner, online_cards};
use spaces_web::mode::{SignedOutNote, use_mode};
use spaces_web::state::Spaces;
use wasm_bindgen::JsCast;

use crate::browser::{confirm, describe_js_error, format_date_time, now_iso};
use crate::doc_editor::Session;
use crate::working_copy::{WorkingCopy, clear_working_copy};
use spaces_web::file_access::{OpenedFile, can_overwrite_files, pick_file_to_open, read_chosen_file};

fn describe_error(error: &Error) -> String {
    match error {
        Error::InvalidDocument(issues) => trf!(
            "Die Datei ist ungültig: {}",
            "The file is invalid: {}",
            issues
                .iter()
                .take(3)
                .map(|i| format!("{}: {}", if i.path.is_empty() { tr("Datei", "File") } else { &i.path }, i.message))
                .collect::<Vec<_>>()
                .join("; ")
        ),
        other => trf!("Die Datei konnte nicht geöffnet werden: {other}", "The file could not be opened: {other}"),
    }
}

/// A list file of the local mode, or a copy downloaded from either mode, which becomes a new local list.
#[component]
fn OpenFileCard(#[prop(into)] on_start: Callback<Session, ()>) -> impl IntoView {
    let error = RwSignal::new(None::<String>);
    let open = move |opened: OpenedFile| {
        error.set(None);
        match read_list_file(&opened.content, &opened.file_name, &now_iso()) {
            Err(e) => error.set(Some(describe_error(&e))),
            Ok(list) => {
                let session = match list {
                    OpenedList::Copy(document) => {
                        let file_name = format!("{}.json", document.name);
                        Session { document, target: None, file_name, saved_to_file: false, draft: None }
                    }
                    OpenedList::Document(document) => Session {
                        document,
                        target: opened.target,
                        file_name: opened.file_name,
                        saved_to_file: true,
                        draft: None,
                    },
                };
                on_start.run(session);
            }
        }
    };
    let handle = move |result: Result<Option<OpenedFile>, wasm_bindgen::JsValue>| match result {
        Ok(Some(opened)) => open(opened),
        Ok(None) => {}
        Err(e) => error.set(Some(trf!(
            "Die Datei konnte nicht geöffnet werden: {}",
            "The file could not be opened: {}",
            describe_js_error(&e)
        ))),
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
            <h2>{tr("Datei öffnen", "Open file")}</h2>
            <p class="muted">{tr("Eure Listen-Datei (JSON) oder eine heruntergeladene Kopie. Die Datei verlässt dein Gerät nicht.", "Your list file (JSON) or a downloaded copy. The file does not leave your device.")}</p>
            {if can_overwrite_files() {
                view! { <button type="button" class="button button--primary" on:click=pick>{tr("Datei wählen …", "Choose file …")}</button> }.into_any()
            } else {
                view! {
                    <label class="button button--primary file-button">
                        {tr("Datei wählen …", "Choose file …")}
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
fn NewListCard(#[prop(into)] on_create: Callback<(String, ShoppingList)>) -> impl IntoView {
    let name = RwSignal::new(String::new());
    let has_name = move || !name.with(|n| n.trim().is_empty());
    let create = move |ev: leptos::ev::SubmitEvent| {
        ev.prevent_default();
        on_create.run((name.get_untracked().trim().to_owned(), create_empty_list()));
    };
    view! {
        <form class="card start-card" on:submit=create>
            <h2>{tr("Neue Liste als Datei", "New list as a file")}</h2>
            <p class="muted">{tr("Beim ersten Speichern legst du die Datei an.", "You create the file when you save for the first time.")}</p>
            <label class="field">
                <span class="field__label">{tr("Name", "Name")}</span>
                <input placeholder=tr("z. B. Wocheneinkauf", "e.g. weekly shopping") maxlength="100"
                    prop:value=move || name.get() on:input=move |ev| name.set(event_target_value(&ev)) />
            </label>
            <div class="button-row">
                <button type="submit" class="button button--primary" disabled=move || !has_name()>{tr("Liste anlegen", "Create list")}</button>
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
    let unsaved = !working_copy.saved_to_file || working_copy.draft != latest.list;
    let name = working_copy.document.name.clone();
    let file_name = working_copy.file_name.clone();
    let copy = StoredValue::new(working_copy);
    let discard = {
        let name = name.clone();
        move |_| {
            if unsaved
                && !confirm(&trf!(
                    "Ungespeicherte Änderungen an «{name}» verwerfen?",
                    "Discard unsaved changes to “{name}”?"
                ))
            {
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
            <h2>{tr("Weiterarbeiten", "Continue working")}</h2>
            <p>
                <strong>{name}</strong>
                <span class="muted">{tr(" · Version ", " · version ")} {latest.version} {tr(" vom ", " of ")} {format_date_time(&latest.saved_at)}</span>
            </p>
            {unsaved.then(|| view! { <p class="banner">{tr("Enthält Änderungen, die noch nicht in «", "Contains changes that are not yet saved in “")} {file_name} {tr("» gespeichert sind.", "”.")}</p> })}
            <div class="button-row">
                <button type="button" class="button button--primary" on:click=resume>{tr("Fortsetzen", "Continue")}</button>
                <button type="button" class="button button--ghost" on:click=discard>{tr("Verwerfen", "Discard")}</button>
            </div>
        </section>
    }
}

/// Both ways to keep a shopping list.
#[component]
pub fn StartScreen(
    working_copy: Option<WorkingCopy>,
    spaces: Spaces,
    starter: Starter<ShoppingList>,
    #[prop(into)] on_start_local: Callback<Session, ()>,
    #[prop(into)] on_create_local: Callback<(String, ShoppingList)>,
    #[prop(into)] on_open_shared: Callback<String>,
) -> impl IntoView {
    let resumable = RwSignal::new(working_copy);
    let mode = use_mode(spaces);
    let online = move || mode.get() == AppMode::Online;
    view! {
        <main class="app">
            <header class="header">
                <div class="header__title">
                    <AppMenu title=Signal::stored(tr("Einkaufen", "Shopping").to_owned()) />
                </div>
                <AccountCorner />
            </header>
            <SignedOutNote spaces />

            <Show when=online>
                <section class="mode">
                    <div class="mode__intro">
                        <h2>{tr("Online", "Online")}</h2>
                        <p class="muted">
                            {tr("Eure Liste auf allen Geräten, für dich allein oder mit anderen geteilt, automatisch abgeglichen. ", "Your list on all devices, just for you or shared with others, synced automatically. ")}
                            {tr("Verschlüsselt auf deinem Gerät – ohne euren Schlüssel kann sie niemand lesen.", "Encrypted on your device – nobody can read them without your key.")}
                        </p>
                    </div>
                    <div class="start-grid">{online_cards(spaces, starter, on_open_shared)}</div>
                </section>
            </Show>
            // Also online: copies and files from before can always be opened.
            <section class="mode">
                <div class="mode__intro">
                    <h2>{tr("Datei auf diesem Gerät", "File on this device")}</h2>
                    <p class="muted">
                        {move || if online() {
                            tr("Eine frühere Listen-Datei oder eine heruntergeladene Kopie öffnen. Sie bleibt auf diesem Gerät, getrennt von online.", "Open an earlier list file or a downloaded copy. It stays on this device, separate from online.")
                        } else {
                            tr("Die Liste als JSON-Datei auf deinem Gerät, ohne Konto und ohne Server – du öffnest und speicherst die Datei selbst.", "The list as a JSON file on your device, without an account or server – you open and save the file yourself.")
                        }}
                    </p>
                </div>
                <div class="start-grid">
                    {move || resumable.get().map(|working_copy| view! {
                        <ResumeCard working_copy on_start=on_start_local on_discard=move || resumable.set(None) />
                    })}
                    <OpenFileCard on_start=on_start_local />
                    <Show when=move || !online()>
                        <NewListCard on_create=on_create_local />
                    </Show>
                </div>
            </section>
        </main>
    }
}
