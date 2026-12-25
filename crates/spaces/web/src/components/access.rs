//! The person's access when there is something to do about it: it ends soon,
//! has ended, or a new link was just opened. Whoever has an access without an
//! end never sees any of this.

use leptos::prelude::*;
use leptos::task::spawn_local;
use spaces_core::links::{EXPIRY_WARNING_DAYS, parse_access};

use super::settings::{confirm_buttons, password_field};
use super::workspace::format_day;
use crate::account::{AccessState, Confirmed, NewAccess, access_state, renew_access, ways};
use crate::browser::window;
use crate::config::app;

const HOW: &str = "Bitte den Admin um einen neuen Zugangslink und füg ihn hier ein. Hast du das schon auf einem \
    anderen Gerät gemacht, lass das Feld leer.";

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
            AccessState::Refused => ("Dein Zugang gilt nicht mehr", format!("Vermutlich ist er abgelaufen. {HOW}")),
            AccessState::NotInAccount => (
                "Neuen Zugang bestätigen",
                "Bestätige, dass du es bist: Dann kommt der neue Zugang in dein Konto. Auf deinen anderen Geräten \
                 brauchst du den Link nicht mehr, wenn der alte abläuft."
                    .to_owned(),
            ),
            AccessState::Expires(day, days) if *days < 0 => {
                ("Dein Zugang ist abgelaufen", format!("Er galt bis {}. {HOW}", format_day(day)))
            }
            AccessState::Expires(day, days) if *days <= EXPIRY_WARNING_DAYS => {
                ("Dein Zugang läuft bald ab", format!("Er gilt bis {}. {HOW}", format_day(day)))
            }
            AccessState::Expires(day, _) if always => {
                ("Dein Zugang", format!("Er gilt bis {}. {HOW}", format_day(day)))
            }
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

/// Password or passkey, and the new link unless it was opened on this device already.
/// Without a link, the account may have the new access from another device.
pub fn renew_form(with_link: bool) -> impl IntoView {
    let link = RwSignal::new(String::new());
    let password = RwSignal::new(String::new());
    let busy = RwSignal::new(false);
    let error = RwSignal::new(None::<String>);
    let known = RwSignal::new(None);
    spawn_local(async move {
        known.try_set(ways(app()).await);
    });
    let run = move |secret: Option<String>| {
        if busy.get_untracked() {
            return;
        }
        let entered = link.get_untracked();
        let new = match parse_access(&entered) {
            _ if !with_link => NewAccess::OnDevice,
            Some(grant) => NewAccess::Link(grant),
            None if entered.trim().is_empty() => NewAccess::FromAccount,
            None => {
                error.set(Some("Das ist kein gültiger Zugangslink.".into()));
                return;
            }
        };
        busy.set(true);
        error.set(None);
        spawn_local(async move {
            let renewed = async { renew_access(new, &Confirmed::with(secret).await?).await };
            match renewed.await {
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
        <form class="stack access-form" on:submit=move |ev| {
            ev.prevent_default();
            if !password.with_untracked(String::is_empty) {
                run(Some(password.get_untracked()));
            }
        }>
            {with_link.then(|| view! {
                <label class="field">
                    <span class="field__label">"Neuer Zugangslink (leer, wenn schon im Konto)"</span>
                    <textarea rows="3" spellcheck="false" autocomplete="off" prop:value=move || link.get()
                        on:input=move |ev| { link.set(event_target_value(&ev)); error.set(None); }></textarea>
                </label>
            })}
            {password_field(known, password)}
            {move || error.get().map(|e| view! { <p class="banner banner--error" role="alert">{e}</p> })}
            {confirm_buttons(known, password, busy, "Übernehmen", move || run(None))}
        </form>
    }
}
