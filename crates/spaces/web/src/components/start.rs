//! The online part of an app's start page. With access (a token from an
//! access link): the spaces of this device, creating a new one, pasting an
//! invitation. Without: pasting an access link, or asking for one.

use leptos::prelude::*;
use leptos::task::spawn_local;
use spaces_core::crypto::{DEFAULT_ITERATIONS, new_kdf_params};
use spaces_core::device::KnownSpace;
use spaces_core::links::{
    DeviceAccess, MAX_REQUEST_MESSAGE, MAX_REQUEST_NAME, SpaceRequest, invite_name, parse_access, parse_invite,
    request_link,
};
use spaces_core::space::{MAX_NAME, create_space, find_by_passphrase, new_space_id};
use spaces_core::{Crypto, Error};
use wasm_bindgen::JsCast;

use super::gate::{MIN_PASSPHRASE, Starter};
use super::switcher::space_name;
use crate::browser::{app_url, can_share, copy_to_clipboard, now_iso, share};
use crate::config::app;
use crate::device::{load_access, store_access, store_key};
use crate::editor::Doc;
use crate::state::Spaces;
use crate::store::open_data_store;
use crate::web_crypto::WebCrypto;

fn select_on_focus(ev: leptos::ev::FocusEvent) {
    if let Some(t) = ev.target().and_then(|t| t.dyn_into::<web_sys::HtmlTextAreaElement>().ok()) {
        t.select();
    }
}

/// The spaces this device knows; None without any.
fn spaces_card(spaces: Vec<KnownSpace>, on_open: Callback<String>) -> Option<impl IntoView> {
    if spaces.is_empty() {
        return None;
    }
    let rows = spaces
        .into_iter()
        .map(|known| {
            let name = space_name(&known.label, &known.id);
            view! {
                <li>
                    <button type="button" class="button button--primary" on:click=move |_| on_open.run(known.id.clone())>
                        {name}
                    </button>
                </li>
            }
        })
        .collect_view();
    let words = app().words;
    Some(view! {
        <section class="card start-card start-card--resume">
            <h2>"Deine " {words.spaces}</h2>
            <p class="muted">"Auf diesem Gerät. Oben in der App wechselst du zwischen ihnen."</p>
            <ul class="space-list">{rows}</ul>
        </section>
    })
}

fn capitalize(text: &str) -> String {
    let mut chars = text.chars();
    chars.next().map(|c| c.to_uppercase().chain(chars).collect()).unwrap_or_default()
}

/// Creates a space: its name, a passphrase, and the app's start option.
fn create_card<D: Doc>(spaces: Spaces, starter: Starter<D>, on_open: Callback<String>) -> impl IntoView {
    let name = RwSignal::new(String::new());
    let passphrase = RwSignal::new(String::new());
    let repeat = RwSignal::new(String::new());
    let option = RwSignal::new(true);
    let busy = RwSignal::new(false);
    let error = RwSignal::new(None::<String>);
    let too_short = move || passphrase.with(|p| p.chars().count() < MIN_PASSPHRASE);
    let mismatch = move || repeat.with(|r| !r.is_empty() && *r != passphrase.get());
    let ready = move || !name.with(|n| n.trim().is_empty()) && !too_short() && passphrase.get() == repeat.get();
    let words = app().words;

    let submit = move |ev: leptos::ev::SubmitEvent| {
        ev.prevent_default();
        if !ready() {
            return;
        }
        let Some(token) = load_access() else { return };
        busy.set(true);
        error.set(None);
        let (label, phrase) = (name.get_untracked().trim().to_owned(), passphrase.get_untracked());
        let document = (starter.document)(starter.option.is_some() && option.get_untracked());
        spawn_local(async move {
            let store = open_data_store(&token);
            let result = async {
                let kdf = new_kdf_params(&WebCrypto, DEFAULT_ITERATIONS);
                let key = WebCrypto.derive_key(&phrase, &kdf).await?;
                // A new id is free, unless chance strikes: then another one.
                for _ in 0..3 {
                    let space = spaces_core::Space { id: new_space_id(&WebCrypto), key: key.clone() };
                    match create_space(&*store, &WebCrypto, &space, &kdf, &label, document.clone(), &now_iso()).await {
                        Ok(_) => {
                            store_key(&space.id, &kdf.salt, &key).await;
                            return Ok(space.id);
                        }
                        Err(Error::Conflict) => continue,
                        Err(e) => return Err(e),
                    }
                }
                Err(Error::Conflict)
            }
            .await;
            busy.try_set(false);
            match result {
                Ok(id) => {
                    spaces.add_created(&DeviceAccess { space_id: id.clone(), token }, &label);
                    on_open.run(id);
                }
                Err(Error::Access) => {
                    error.try_set(Some("Der Zugang gilt nicht (mehr). Bitte um einen neuen Zugangslink.".into()));
                }
                Err(e) => {
                    error.try_set(Some(e.to_string()));
                }
            }
        });
    };

    view! {
        <form class="card start-card setup" on:submit=submit>
            <h2>{format!("{} anlegen", capitalize(words.a_new_space))}</h2>
            <p class="muted">
                "Für dich allein oder zum Teilen: Andere lädst du danach unter «Mehr» ein. Die Passphrase verschlüsselt "
                {words.content} " auf deinem Gerät – ohne sie kann niemand die Daten lesen, auch nicht der Admin. "
                "Lege sie in einem Passwortmanager ab; wer sie vergisst, kommt nicht mehr an die Daten. "
                "Mit der Passphrase findest du es auf einem neuen Gerät wieder."
            </p>
            <label class="field">
                <span class="field__label">"Name"</span>
                <input maxlength=MAX_NAME.to_string() placeholder=format!("z. B. {}", words.example)
                    prop:value=move || name.get() on:input=move |ev| name.set(event_target_value(&ev)) />
                <span class="field__hint">"Der Name ist nicht verschlüsselt: Der Admin und alle mit einem Zugangslink können ihn sehen, den Inhalt nicht."</span>
            </label>
            <label class="field" class:field--invalid=move || !passphrase.with(String::is_empty) && too_short()>
                <span class="field__label">"Passphrase (mindestens " {MIN_PASSPHRASE} " Zeichen, z. B. vier Wörter)"</span>
                <input type="password" autocomplete="new-password"
                    prop:value=move || passphrase.get() on:input=move |ev| passphrase.set(event_target_value(&ev)) />
            </label>
            <label class="field" class:field--invalid=mismatch>
                <span class="field__label">"Passphrase wiederholen"</span>
                <input type="password" autocomplete="new-password"
                    prop:value=move || repeat.get() on:input=move |ev| repeat.set(event_target_value(&ev)) />
                <Show when=mismatch><span class="field__error">"Stimmt nicht überein"</span></Show>
            </label>
            {starter.option.map(|label| view! {
                <label class="checkbox">
                    <input type="checkbox" prop:checked=move || option.get() on:change=move |ev| option.set(event_target_checked(&ev)) />
                    {label}
                </label>
            })}
            <button type="submit" class="button button--primary" disabled=move || busy.get() || !ready()>
                {move || if busy.get() { "Lege an …" } else { "Anlegen" }}
            </button>
            {move || error.get().map(|e| view! { <p class="banner banner--error" role="alert">{e}</p> })}
        </form>
    }
}

/// Paste a link: an invitation to a space, or an access link.
fn paste_card(spaces: Spaces, has_access: bool, on_access: Callback<()>, on_open: Callback<String>) -> impl IntoView {
    let text = RwSignal::new(String::new());
    let error = RwSignal::new(None::<String>);
    let submit = move |ev: leptos::ev::SubmitEvent| {
        ev.prevent_default();
        let pasted = text.get_untracked();
        if let Some(access) = parse_invite(&pasted) {
            spaces.join_named(&access, invite_name(&pasted).as_deref());
            on_open.run(access.space_id);
        } else if let Some(token) = parse_access(&pasted) {
            store_access(&token);
            text.set(String::new());
            on_access.run(());
        } else {
            error.set(Some("Das ist kein gültiger Link.".into()));
        }
    };
    let words = app().words;
    let (title, intro) = if has_access {
        ("Einladung einfügen", format!("Hat dich jemand zu {} eingeladen? ", words.a_space))
    } else {
        ("Zugang", format!("Für {} online brauchst du einen Zugangslink oder eine Einladung. ", words.spaces))
    };
    view! {
        <form class="card start-card" on:submit=submit>
            <h2>{title}</h2>
            <p class="muted">
                {intro}
                "Öffne den Link, den du bekommen hast, oder füge ihn hier ein – z. B. in der App auf dem Home-Bildschirm."
            </p>
            <label class="field">
                <span class="field__label">"Link"</span>
                <textarea rows="3" spellcheck="false" prop:value=move || text.get()
                    on:input=move |ev| { text.set(event_target_value(&ev)); error.set(None); }></textarea>
            </label>
            <button type="submit" class="button button--primary" disabled=move || text.with(|t| t.trim().is_empty())>"Weiter"</button>
            {move || error.get().map(|e| view! { <p class="banner banner--error" role="alert">{e}</p> })}
        </form>
    }
}

/// A person on a new device (or who lost the link) finds their spaces with the passphrase.
fn recover_card<D: Doc>(spaces: Spaces, on_open: Callback<String>) -> impl IntoView {
    let passphrase = RwSignal::new(String::new());
    let busy = RwSignal::new(false);
    let result = RwSignal::new(None::<Result<Vec<String>, String>>);
    let words = app().words;
    let submit = move |ev: leptos::ev::SubmitEvent| {
        ev.prevent_default();
        let Some(token) = load_access() else { return };
        let phrase = passphrase.get_untracked();
        busy.set(true);
        result.set(None);
        spawn_local(async move {
            let store = open_data_store(&token);
            let known: Vec<String> = spaces.all().into_iter().map(|k| k.id).collect();
            let outcome = match find_by_passphrase::<_, D>(&*store, &WebCrypto, &phrase, &known).await {
                Ok(found) => {
                    let mut names = Vec::new();
                    for f in &found {
                        store_key(&f.space.id, &f.kdf.salt, &f.space.key).await;
                        let access = DeviceAccess { space_id: f.space.id.clone(), token: token.clone() };
                        spaces.add_created(&access, &f.name);
                        names.push(space_name(&f.name, &f.space.id));
                    }
                    if let Some(first) = found.first() {
                        on_open.run(first.space.id.clone());
                    }
                    Ok(names)
                }
                Err(e) => Err(e.to_string()),
            };
            busy.try_set(false);
            result.try_set(Some(outcome));
        });
    };
    view! {
        <form class="card start-card" on:submit=submit>
            <h2>"Wiederfinden"</h2>
            <p class="muted">
                "Neues Gerät oder Link verloren? Mit der Passphrase findet die App deine " {words.spaces}
                " wieder und fügt sie diesem Gerät hinzu. Das dauert einen Moment."
            </p>
            <label class="field">
                <span class="field__label">"Passphrase"</span>
                <input type="password" autocomplete="current-password"
                    prop:value=move || passphrase.get() on:input=move |ev| passphrase.set(event_target_value(&ev)) />
            </label>
            <button type="submit" class="button" disabled=move || busy.get() || passphrase.with(String::is_empty)>
                {move || if busy.get() { "Suche …" } else { "Suchen" }}
            </button>
            {move || result.get().map(|r| match r {
                Ok(names) if names.is_empty() => view! {
                    <p class="banner" role="status">
                        "Keine weiteren " {words.spaces} " mit dieser Passphrase gefunden."
                    </p>
                }.into_any(),
                Ok(names) => view! { <p class="banner" role="status">"Gefunden: " {names.join(", ")}</p> }.into_any(),
                Err(e) => view! { <p class="banner banner--error" role="alert">{e}</p> }.into_any(),
            })}
        </form>
    }
}

/// Without access: a request the admin answers with an access link.
fn request_card() -> impl IntoView {
    let name = RwSignal::new(String::new());
    let message = RwSignal::new(String::new());
    let link = RwSignal::new(None::<String>);
    let copied = RwSignal::new(false);
    let title = app().title;
    let submit = move |ev: leptos::ev::SubmitEvent| {
        ev.prevent_default();
        let request = SpaceRequest { name: name.get_untracked(), message: message.get_untracked() };
        let url = request_link(&request, &app_url());
        link.set(Some(url.clone()));
        copied.set(false);
        let text = format!("Zugang für {title}: {}", request.name.trim());
        spawn_local(async move {
            if can_share() {
                match share("Zugang anfragen", Some(&text), &url).await {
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
            <h2>"Zugang anfragen"</h2>
            <p class="muted">
                "Du bekommst einen Link, den du der Person schickst, die die Apps betreut – z. B. per Signal oder Mail. "
                "Sie schickt dir einen Zugangslink zurück; er gilt für alle Apps."
            </p>
            <label class="field">
                <span class="field__label">"Dein Name"</span>
                <input maxlength=MAX_REQUEST_NAME.to_string() placeholder="z. B. Anna"
                    prop:value=move || name.get()
                    on:input=move |ev| { name.set(event_target_value(&ev)); link.set(None); } />
            </label>
            <label class="field">
                <span class="field__label">"Nachricht (optional)"</span>
                <textarea rows="2" maxlength=MAX_REQUEST_MESSAGE.to_string()
                    prop:value=move || message.get()
                    on:input=move |ev| { message.set(event_target_value(&ev)); link.set(None); }></textarea>
            </label>
            <button type="submit" class="button" disabled=move || name.with(|n| n.trim().is_empty())>"Anfrage teilen"</button>
            {move || link.get().map(|url| view! {
                <div class="stack">
                    <p class="muted">
                        {move || if copied.get() {
                            "Der Link ist kopiert. Schick ihn jetzt an die Person, die die Apps betreut:"
                        } else {
                            "Schick diesen Link an die Person, die die Apps betreut:"
                        }}
                    </p>
                    <textarea class="invite-link" readonly rows="3" prop:value=url on:focus=select_on_focus></textarea>
                    <p class="muted">"Der Link enthält nur deinen Namen und die Nachricht, nichts Geheimes."</p>
                </div>
            })}
        </form>
    }
}

/// Everything online on the start page. `on_open` opens the space with this id.
pub fn online_cards<D: Doc>(spaces: Spaces, starter: Starter<D>, on_open: Callback<String>) -> impl IntoView {
    let has_access = RwSignal::new(load_access().is_some());
    let on_access = Callback::new(move |()| has_access.set(true));
    move || {
        if has_access.get() {
            view! {
                {spaces_card(spaces.all(), on_open)}
                {create_card(spaces, starter, on_open)}
                {paste_card(spaces, true, on_access, on_open)}
                {recover_card::<D>(spaces, on_open)}
            }
            .into_any()
        } else {
            view! {
                {paste_card(spaces, false, on_access, on_open)}
                {request_card()}
            }
            .into_any()
        }
    }
}
