//! Leads people from the password to passkeys, one step at a time: who has
//! none is asked to add one; once it has proven itself, the app suggests to do
//! without the password. Both can wait.

use leptos::html;
use leptos::prelude::*;
use leptos::task::spawn_local;

use super::settings::{add_passkey_form, drop_password_form};
use crate::account::{PROVEN_SIGN_INS, Ways, ways};
use crate::browser::{load_setting, location_hash, now_millis, store_setting};
use crate::config::app;
use crate::passkey;

/// «Später» holds for so long on this device.
const LATER_MILLIS: f64 = 14.0 * 24.0 * 3_600_000.0;

#[derive(Clone, Copy, PartialEq, Eq)]
enum Prompt {
    Add,
    DropPassword,
}

impl Prompt {
    fn for_account(ways: &Ways) -> Option<Self> {
        let prompt = match (ways.password, ways.passkeys.is_empty()) {
            (true, true) => Self::Add,
            (true, false) if ways.sign_ins >= PROVEN_SIGN_INS => Self::DropPassword,
            _ => return None,
        };
        let later = load_setting(prompt.key()).and_then(|t| t.parse::<f64>().ok());
        later.is_none_or(|until| now_millis() > until).then_some(prompt)
    }

    fn key(self) -> &'static str {
        match self {
            Self::Add => "spaces:passkey-prompt-later",
            Self::DropPassword => "spaces:password-prompt-later",
        }
    }
}

/// Shows nothing if there is nothing to suggest, or on a page of its own
/// (settings, a link just opened).
#[component]
pub fn PasskeyPrompt() -> impl IntoView {
    let open = RwSignal::new(None::<Prompt>);
    let known = RwSignal::new(None::<Ways>);
    if passkey::supported() && location_hash().len() <= 1 {
        spawn_local(async move {
            let found = ways(app()).await;
            let prompt = found.as_ref().and_then(Prompt::for_account);
            known.try_set(found);
            open.try_set(prompt);
        });
    }
    move || open.get().map(|prompt| prompt_dialog(prompt, open, known))
}

fn prompt_dialog(prompt: Prompt, open: RwSignal<Option<Prompt>>, known: RwSignal<Option<Ways>>) -> impl IntoView {
    let dialog = NodeRef::<html::Dialog>::new();
    let done = RwSignal::new(false);
    Effect::new(move |_| {
        if let Some(dialog) = dialog.get()
            && !dialog.open()
        {
            let _ = dialog.show_modal();
        }
    });
    let close = move || {
        if !done.get_untracked() {
            store_setting(prompt.key(), &(now_millis() + LATER_MILLIS).to_string());
        }
        open.set(None);
    };
    let finished = Callback::new(move |()| {
        done.try_set(true);
    });
    let (title, text) = match prompt {
        Prompt::Add => (
            "Einfacher anmelden mit Passkey",
            "Leg einen Passkey an: Dann meldest du dich auf neuen Geräten mit Face ID, Fingerabdruck oder PIN an, ohne \
             Benutzername und Passwort. Das ist auch sicherer, weil niemand einen Passkey erraten kann.",
        ),
        Prompt::DropPassword => (
            "Brauchst du dein Passwort noch?",
            "Du hast dich schon mehrmals mit deinem Passkey angemeldet. Entfernst du das Passwort, kann es niemand mehr \
             erraten oder abfangen.",
        ),
    };
    view! {
        <dialog node_ref=dialog class="login-gate admin" aria-labelledby="passkey-prompt-title" on:close=move |_| close()>
            <h2 id="passkey-prompt-title">{title}</h2>
            <div class="login-gate__form">
            <p class="muted">{text}</p>
            {match prompt {
                Prompt::Add => add_passkey_form(app(), known, finished).into_any(),
                Prompt::DropPassword => drop_password_form(app(), finished).into_any(),
            }}
            <div class="button-row">
                <button type="button" class="button button--ghost" on:click=move |_| close()>
                    {move || if done.get() { "Schliessen" } else { "Später" }}
                </button>
            </div>
            </div>
        </dialog>
    }
}
