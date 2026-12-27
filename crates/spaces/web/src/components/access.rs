//! The person's access when there is something to do about it: it ends soon,
//! has ended, or a new link was just opened. Whoever has an access without an
//! end never sees any of this.

use leptos::prelude::*;
use leptos::task::spawn_local;
use spaces_core::lang::tr;
use spaces_core::links::{EXPIRY_WARNING_DAYS, parse_access};
use spaces_core::trf;

use super::settings::{confirm_buttons, password_field};
use super::workspace::format_day;
use crate::account::{AccessState, Confirmed, NewAccess, access_state, renew_access, ways};
use crate::browser::window;
use crate::config::app;

fn how() -> &'static str {
    tr(
        "Bitte den Admin um einen neuen Zugangslink und füg ihn hier ein. Hast du das schon auf einem \
    anderen Gerät gemacht, lass das Feld leer.",
        "Ask the admin for a new access link and paste it here. If you have already done that on another device, leave the field empty.",
    )
}

/// For the start pages; in the settings (`always`) also while the end is far off.
#[component]
pub fn AccessCard(#[prop(optional)] always: bool) -> impl IntoView {
    let state = RwSignal::new(None::<AccessState>);
    spawn_local(async move {
        state.try_set(access_state().await);
    });
    move || {
        let state = state.get()?;
        let how = how();
        let (title, text) = match &state {
            AccessState::Refused => (tr("Dein Zugang gilt nicht mehr", "Your access is no longer valid"), trf!("Vermutlich ist er abgelaufen. {how}", "It has probably expired. {how}")),
            AccessState::NotInAccount => (
                tr("Neuen Zugang bestätigen", "Confirm new access"),
                tr("Bestätige, dass du es bist: Dann kommt der neue Zugang in dein Konto. Auf deinen anderen Geräten \
                 brauchst du den Link nicht mehr, wenn der alte abläuft.", "Confirm that it is you: then the new access goes into your account. You will not need the link on your other devices when the old one expires.")
                    .to_owned(),
            ),
            AccessState::Expires(day, days) if *days < 0 => {
                (tr("Dein Zugang ist abgelaufen", "Your access has expired"), trf!("Er galt bis {}. {how}", "It was valid until {}. {how}", format_day(day)))
            }
            AccessState::Expires(day, days) if *days <= EXPIRY_WARNING_DAYS => {
                (tr("Dein Zugang läuft bald ab", "Your access expires soon"), trf!("Er gilt bis {}. {how}", "It is valid until {}. {how}", format_day(day)))
            }
            AccessState::Expires(day, _) if always => {
                (tr("Dein Zugang", "Your access"), trf!("Er gilt bis {}. {how}", "It is valid until {}. {how}", format_day(day)))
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
                error.set(Some(tr("Das ist kein gültiger Zugangslink.", "This is not a valid access link.").into()));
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
                    <span class="field__label">{tr("Neuer Zugangslink (leer, wenn schon im Konto)", "New access link (empty if already in the account)")}</span>
                    <textarea rows="3" spellcheck="false" autocomplete="off" prop:value=move || link.get()
                        on:input=move |ev| { link.set(event_target_value(&ev)); error.set(None); }></textarea>
                </label>
            })}
            {password_field(known, password)}
            {move || error.get().map(|e| view! { <p class="banner banner--error" role="alert">{e}</p> })}
            {confirm_buttons(known, password, busy, tr("Übernehmen", "Apply"), move || run(None))}
        </form>
    }
}
