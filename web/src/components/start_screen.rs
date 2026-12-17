//! Entry point with both modes: a local plan in a file on this device (like
//! the budget app), or a shared, encrypted plan in the GitHub data repository.

use leptos::prelude::*;
use leptos::task::spawn_local;
use mahlzeiten_core::links::{
    DeviceAccess, MAX_REQUEST_MESSAGE, MAX_REQUEST_NAME, SpaceRequest, parse_invite, request_link,
};
use mahlzeiten_core::storage::Error;
use mahlzeiten_core::storage::plan_document::{OpenedPlan, latest_revision, read_plan_file};
use mahlzeiten_core::{MealPlan, create_empty_plan, create_example_plan};
use spaces_core::device::KnownSpace;
use spaces_web::components::switcher::space_name;
use wasm_bindgen::JsCast;

use crate::browser::{
    app_url, can_share, confirm, copy_to_clipboard, describe_js_error, format_date_time, now_iso, share,
};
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

fn select_on_focus(ev: leptos::ev::FocusEvent) {
    if let Some(t) = ev.target().and_then(|t| t.dyn_into::<web_sys::HtmlTextAreaElement>().ok()) {
        t.select();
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
            <h2>"Neuer lokaler Plan"</h2>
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
fn SpacesCard(spaces: Vec<KnownSpace>, #[prop(into)] on_open_shared: Callback<String>) -> impl IntoView {
    let rows = spaces
        .into_iter()
        .map(|known| {
            let name = space_name(&known.label, &known.id);
            view! {
                <li>
                    <button type="button" class="button button--primary" on:click=move |_| on_open_shared.run(known.id.clone())>
                        {name}
                    </button>
                </li>
            }
        })
        .collect_view();
    view! {
        <section class="card start-card start-card--resume">
            <h2>"Gemeinsame Pläne"</h2>
            <p class="muted">"Dieses Gerät ist bei diesen Haushalten angemeldet. Oben in der App wechselst du zwischen ihnen."</p>
            <ul class="space-list">{rows}</ul>
        </section>
    }
}

#[component]
fn InviteCard(has_spaces: bool, #[prop(into)] on_join: Callback<DeviceAccess>) -> impl IntoView {
    let text = RwSignal::new(String::new());
    let error = RwSignal::new(None::<String>);
    let submit = move |ev: leptos::ev::SubmitEvent| {
        ev.prevent_default();
        match parse_invite(&text.get_untracked()) {
            Some(access) => on_join.run(access),
            None => error.set(Some("Das ist kein gültiger Einladungslink.".into())),
        }
    };
    view! {
        <form class="card start-card" on:submit=submit>
            <h2>{if has_spaces { "Weiteren Haushalt hinzufügen" } else { "Einladung einfügen" }}</h2>
            <p class="muted">
                "Gemeinsame Pläne gibt es nur mit Einladung. Öffne den Link, den du bekommen hast, oder füge ihn hier ein – "
                "z. B. in der App auf dem Home-Bildschirm."
                {has_spaces.then_some(" Die Haushalte, bei denen du schon angemeldet bist, bleiben erhalten.")}
            </p>
            <label class="field">
                <span class="field__label">"Einladungslink"</span>
                <textarea rows="3" spellcheck="false" prop:value=move || text.get()
                    on:input=move |ev| { text.set(event_target_value(&ev)); error.set(None); }></textarea>
            </label>
            <button type="submit" class="button button--primary" disabled=move || text.with(|t| t.trim().is_empty())>"Weiter"</button>
            {move || error.get().map(|e| view! { <p class="banner banner--error" role="alert">{e}</p> })}
        </form>
    }
}

/// For a household without invitation: a request the admin can approve with one click.
#[component]
fn RequestCard() -> impl IntoView {
    let name = RwSignal::new(String::new());
    let message = RwSignal::new(String::new());
    let link = RwSignal::new(None::<String>);
    let copied = RwSignal::new(false);
    let submit = move |ev: leptos::ev::SubmitEvent| {
        ev.prevent_default();
        let request = SpaceRequest { name: name.get_untracked(), message: message.get_untracked() };
        let url = request_link(&request, &app_url());
        link.set(Some(url.clone()));
        copied.set(false);
        let text = format!("Anfrage für den Mahlzeitenplan: «{}»", request.name.trim());
        spawn_local(async move {
            if can_share() {
                match share("Anfrage für den Mahlzeitenplan", Some(&text), &url).await {
                    Ok(()) | Err(true) => return, // shared, or closed by the user; the link stays below
                    Err(false) => {}
                }
            }
            if copy_to_clipboard(&url).await {
                copied.try_set(true);
            }
        });
    };
    view! {
        <form class="card start-card" on:submit=submit>
            <h2>"Noch keine Einladung?"</h2>
            <p class="muted">
                "Frag hier einen Zugang an. Du bekommst einen Link, den du der Person schickst, die die App betreut – z. B. per Signal "
                "oder Mail. Sobald sie euren Haushalt freigeschaltet hat, schickt sie dir einen Einladungslink zurück."
            </p>
            <label class="field">
                <span class="field__label">"Name eures Haushalts"</span>
                <input maxlength=MAX_REQUEST_NAME.to_string() placeholder="z. B. WG Bern" prop:value=move || name.get()
                    on:input=move |ev| { name.set(event_target_value(&ev)); link.set(None); } />
            </label>
            <label class="field">
                <span class="field__label">"Nachricht (wer ihr seid)"</span>
                <textarea rows="2" maxlength=MAX_REQUEST_MESSAGE.to_string() placeholder="z. B. Hallo, hier sind Anna und Luca"
                    prop:value=move || message.get()
                    on:input=move |ev| { message.set(event_target_value(&ev)); link.set(None); }></textarea>
            </label>
            <button type="submit" class="button" disabled=move || name.with(|n| n.trim().is_empty())>"Anfrage teilen"</button>
            {move || link.get().map(|url| view! {
                <div class="stack">
                    <p class="muted">
                        {move || if copied.get() {
                            "Der Link ist kopiert. Schick ihn jetzt an die Person, die die App betreut:"
                        } else {
                            "Schick diesen Link an die Person, die die App betreut:"
                        }}
                    </p>
                    <textarea class="invite-link" readonly rows="3" prop:value=url on:focus=select_on_focus></textarea>
                    <p class="muted">"Der Link enthält nur den Namen und die Nachricht, nichts Geheimes."</p>
                </div>
            })}
        </form>
    }
}

#[component]
pub fn StartScreen(
    working_copy: Option<WorkingCopy>,
    /// The shared households this device is logged in to.
    spaces: Vec<KnownSpace>,
    #[prop(into)] on_start_local: Callback<Session, ()>,
    #[prop(into)] on_create_local: Callback<(String, MealPlan)>,
    #[prop(into)] on_open_shared: Callback<String>,
    #[prop(into)] on_join: Callback<DeviceAccess>,
) -> impl IntoView {
    let resumable = RwSignal::new(working_copy);
    view! {
        <main class="app">
            <header class="header"><h1>"Mahlzeitenplan"</h1></header>

            <section class="mode">
                <div class="mode__intro">
                    <h2>"Gemeinsam"</h2>
                    <p class="muted">
                        "Ein Plan für alle Geräte eines Haushalts, automatisch abgeglichen. Verschlüsselt mit eurer Passphrase und "
                        "gespeichert im privaten Daten-Repository."
                    </p>
                </div>
                <div class="start-grid">
                    {(!spaces.is_empty()).then(|| view! { <SpacesCard spaces=spaces.clone() on_open_shared /> })}
                    <InviteCard has_spaces=!spaces.is_empty() on_join />
                    <RequestCard />
                </div>
            </section>

            <section class="mode">
                <div class="mode__intro">
                    <h2>"Lokal"</h2>
                    <p class="muted">
                        "Ein Plan als JSON-Datei auf deinem Gerät, ohne Konto und ohne Server – du öffnest und speicherst die Datei selbst."
                    </p>
                </div>
                <div class="start-grid">
                    {move || resumable.get().map(|working_copy| view! {
                        <ResumeCard working_copy on_start=on_start_local on_discard=move || resumable.set(None) />
                    })}
                    <OpenFileCard on_start=on_start_local />
                    <NewPlanCard on_create=on_create_local />
                </div>
            </section>
        </main>
    }
}
