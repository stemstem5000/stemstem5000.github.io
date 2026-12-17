//! Cards for an app's start page: the spaces of this device, pasting an
//! invitation, and asking the admin for a new space.

use leptos::prelude::*;
use leptos::task::spawn_local;
use spaces_core::device::KnownSpace;
use spaces_core::links::{
    DeviceAccess, MAX_REQUEST_MESSAGE, MAX_REQUEST_NAME, SpaceRequest, parse_invite, request_link,
};
use wasm_bindgen::JsCast;

use super::switcher::space_name;
use crate::browser::{app_url, can_share, copy_to_clipboard, share};
use crate::config::app;

fn select_on_focus(ev: leptos::ev::FocusEvent) {
    if let Some(t) = ev.target().and_then(|t| t.dyn_into::<web_sys::HtmlTextAreaElement>().ok()) {
        t.select();
    }
}

/// The spaces this device is logged in to; None without any.
pub fn spaces_card(spaces: Vec<KnownSpace>, on_open: Callback<String>) -> Option<impl IntoView> {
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
            <h2>{words.spaces}</h2>
            <p class="muted">
                "Dieses Gerät ist bei diesen " {words.spaces} " angemeldet. Oben in der App wechselst du zwischen ihnen."
            </p>
            <ul class="space-list">{rows}</ul>
        </section>
    })
}

/// Paste an invitation link (e.g. in the app on the home screen, where links do not open the app).
pub fn invite_card(has_spaces: bool, on_join: Callback<DeviceAccess>) -> impl IntoView {
    let text = RwSignal::new(String::new());
    let error = RwSignal::new(None::<String>);
    let submit = move |ev: leptos::ev::SubmitEvent| {
        ev.prevent_default();
        match parse_invite(&text.get_untracked()) {
            Some(access) => on_join.run(access),
            None => error.set(Some("Das ist kein gültiger Einladungslink.".into())),
        }
    };
    let words = app().words;
    view! {
        <form class="card start-card" on:submit=submit>
            <h2>{if has_spaces { format!("{} hinzufügen", words.another_space) } else { "Einladung einfügen".to_owned() }}</h2>
            <p class="muted">
                "Gemeinsame " {words.spaces} " gibt es nur mit Einladung. Öffne den Link, den du bekommen hast, oder füge ihn "
                "hier ein – z. B. in der App auf dem Home-Bildschirm."
                {has_spaces.then(|| format!(" Die {}, die du schon hast, bleiben erhalten.", words.spaces))}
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

/// Without an invitation: a request the admin approves with one click.
pub fn request_card() -> impl IntoView {
    let name = RwSignal::new(String::new());
    let message = RwSignal::new(String::new());
    let link = RwSignal::new(None::<String>);
    let copied = RwSignal::new(false);
    let (title, words) = (app().title, app().words);
    let submit = move |ev: leptos::ev::SubmitEvent| {
        ev.prevent_default();
        let request = SpaceRequest { name: name.get_untracked(), message: message.get_untracked() };
        let url = request_link(&request, &app_url());
        link.set(Some(url.clone()));
        copied.set(false);
        let text = format!("Anfrage für {title}: «{}»", request.name.trim());
        spawn_local(async move {
            if can_share() {
                match share(&format!("Anfrage für {title}"), Some(&text), &url).await {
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
                "Frag hier " {words.a_new_space} " an. Du bekommst einen Link, den du der Person schickst, die die App "
                "betreut – z. B. per Signal oder Mail. Sobald sie ihn freigeschaltet hat, schickt sie dir einen Einladungslink zurück."
            </p>
            <label class="field">
                <span class="field__label">"Name"</span>
                <input maxlength=MAX_REQUEST_NAME.to_string() placeholder=format!("z. B. {}", words.example)
                    prop:value=move || name.get()
                    on:input=move |ev| { name.set(event_target_value(&ev)); link.set(None); } />
            </label>
            <label class="field">
                <span class="field__label">"Nachricht (wer du bist)"</span>
                <textarea rows="2" maxlength=MAX_REQUEST_MESSAGE.to_string() placeholder="z. B. Hallo, hier ist Anna"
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
