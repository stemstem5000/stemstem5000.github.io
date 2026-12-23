//! The person's access when there is something to do about it: it ends soon,
//! has ended, or a new link was just opened. Whoever has an access without an
//! end never sees any of this.

use leptos::prelude::*;
use leptos::task::spawn_local;
use spaces_core::links::{EXPIRY_WARNING_DAYS, parse_access};

use super::settings::password_input;
use super::workspace::format_day;
use crate::account::{AccessState, access_state, renew_access};
use crate::browser::window;

/// For the start pages; in the settings (`always`) also while the end is far off.
#[component]
pub fn AccessCard(#[prop(optional)] always: bool) -> impl IntoView {
    let state = RwSignal::new(None::<AccessState>);
    spawn_local(async move {
        state.try_set(access_state().await);
    });
    move || {
        let state = state.get()?;
        let (title, text) = match &state {
            AccessState::Refused => (
                "Dein Zugang gilt nicht mehr",
                "Vermutlich ist er abgelaufen. Bitte den Admin um einen neuen Zugangslink und füg ihn hier ein. Deine \
                 Daten bleiben erhalten."
                    .to_owned(),
            ),
            AccessState::NotInAccount => (
                "Neuen Zugang bestätigen",
                "Mit deinem Passwort kommt der neue Zugang in dein Konto und gilt dann auch auf deinen anderen Geräten."
                    .to_owned(),
            ),
            AccessState::Expires(day, days) if *days < 0 => (
                "Dein Zugang ist abgelaufen",
                format!("Er galt bis {}. Bitte den Admin um einen neuen Zugangslink und füg ihn hier ein.", format_day(day)),
            ),
            AccessState::Expires(day, days) if *days <= EXPIRY_WARNING_DAYS => (
                "Dein Zugang läuft bald ab",
                format!("Er gilt bis {}. Bitte den Admin um einen neuen Zugangslink und füg ihn hier ein.", format_day(day)),
            ),
            AccessState::Expires(day, _) if always => (
                "Dein Zugang",
                format!("Er gilt bis {}. Hast du vom Admin schon einen neuen Zugangslink, füg ihn hier ein.", format_day(day)),
            ),
            AccessState::Expires(..) => return None,
        };
        Some(view! {
            <section class="card start-card stack">
                <h2>{title}</h2>
                <p class="muted">{text}</p>
                {renew_form(state != AccessState::NotInAccount)}
            </section>
        })
    }
}

/// The new link (unless it was opened on this device already) and the password.
pub fn renew_form(with_link: bool) -> impl IntoView {
    let link = RwSignal::new(String::new());
    let password = RwSignal::new(String::new());
    let busy = RwSignal::new(false);
    let error = RwSignal::new(None::<String>);
    let ready = move || !password.with(String::is_empty) && (!with_link || !link.with(|l| l.trim().is_empty()));
    let submit = move |ev: leptos::ev::SubmitEvent| {
        ev.prevent_default();
        if busy.get_untracked() || !untrack(ready) {
            return;
        }
        let grant = parse_access(&link.get_untracked());
        if with_link && grant.is_none() {
            error.set(Some("Das ist kein gültiger Zugangslink.".into()));
            return;
        }
        busy.set(true);
        error.set(None);
        let secret = password.get_untracked();
        spawn_local(async move {
            match renew_access(grant.as_ref(), &secret).await {
                // Everything on the page starts over with the new access.
                Ok(()) => {
                    let _ = window().location().reload();
                }
                Err(e) => {
                    error.try_set(Some(e.to_string()));
                    busy.try_set(false);
                }
            }
        });
    };
    view! {
        <form class="stack access-form" on:submit=submit>
            {with_link.then(|| view! {
                <label class="field">
                    <span class="field__label">"Neuer Zugangslink"</span>
                    <textarea rows="3" spellcheck="false" autocomplete="off" prop:value=move || link.get()
                        on:input=move |ev| { link.set(event_target_value(&ev)); error.set(None); }></textarea>
                </label>
            })}
            {password_input(password, "Dein Passwort", "current-password")}
            {move || error.get().map(|e| view! { <p class="banner banner--error" role="alert">{e}</p> })}
            <div>
                <button type="submit" class="button" disabled=move || busy.get() || !ready()>
                    {move || if busy.get() { "Einen Moment …" } else { "Übernehmen" }}
                </button>
            </div>
        </form>
    }
}
