//! Leads people from the password to passkeys: who has none is asked to add
//! one, which can wait. After a few sign-ins with it the password goes by
//! itself (`crate::account`); then the recovery key shows here until the
//! person says it is saved.

use leptos::html;
use leptos::prelude::*;
use leptos::task::spawn_local;
use spaces_core::lang::tr;

use super::settings::{add_passkey_form, save_key_view};
use crate::account::{Ways, key_to_save, ways};
use crate::browser::{load_setting, location_hash, now_millis, store_setting};
use crate::config::app;
use crate::passkey;

/// «Später» holds for so long on this device.
const LATER_MILLIS: f64 = 14.0 * 24.0 * 3_600_000.0;
const LATER_KEY: &str = "spaces:passkey-prompt-later";

#[derive(Clone, PartialEq, Eq)]
enum Prompt {
    Add,
    /// The password is gone: the recovery key.
    SaveKey(String),
}

fn prompt_for(ways: &Ways) -> Option<Prompt> {
    if let Some(key) = key_to_save() {
        return Some(Prompt::SaveKey(key));
    }
    let later = load_setting(LATER_KEY).and_then(|t| t.parse::<f64>().ok());
    // Not on a page of its own (settings, a link just opened).
    let wanted = ways.password && ways.passkeys.is_empty() && passkey::supported() && location_hash().len() <= 1;
    (wanted && later.is_none_or(|until| now_millis() > until)).then_some(Prompt::Add)
}

/// Shows nothing if there is nothing to say.
#[component]
pub fn PasskeyPrompt() -> impl IntoView {
    let open = RwSignal::new(None::<Prompt>);
    let known = RwSignal::new(None::<Ways>);
    spawn_local(async move {
        let found = ways(app()).await;
        let prompt = found.as_ref().and_then(prompt_for);
        known.try_set(found);
        open.try_set(prompt);
    });
    move || {
        open.get().map(|prompt| match prompt {
            Prompt::Add => add_dialog(open, known).into_any(),
            Prompt::SaveKey(key) => save_key_dialog(key, open).into_any(),
        })
    }
}

fn show(dialog: NodeRef<html::Dialog>) {
    if let Some(dialog) = dialog.get()
        && !dialog.open()
    {
        let _ = dialog.show_modal();
    }
}

/// Stays until the person says the key is saved.
fn save_key_dialog(key: String, open: RwSignal<Option<Prompt>>) -> impl IntoView {
    let dialog = NodeRef::<html::Dialog>::new();
    Effect::new(move |_| show(dialog));
    view! {
        <dialog node_ref=dialog class="login-gate admin" aria-labelledby="save-key-title"
            on:cancel=move |ev: web_sys::Event| ev.prevent_default()
            // Browsers let a second Escape through.
            on:close=move |_| show(dialog)>
            <h2 id="save-key-title">{tr("Speichere diesen Schlüssel", "Save this key")}</h2>
            <div class="login-gate__form">{save_key_view(key, Callback::new(move |()| open.set(None)))}</div>
        </dialog>
    }
}

fn add_dialog(open: RwSignal<Option<Prompt>>, known: RwSignal<Option<Ways>>) -> impl IntoView {
    let dialog = NodeRef::<html::Dialog>::new();
    let done = RwSignal::new(false);
    Effect::new(move |_| show(dialog));
    let close = move || {
        if !done.get_untracked() {
            store_setting(LATER_KEY, &(now_millis() + LATER_MILLIS).to_string());
        }
        open.set(None);
    };
    let finished = Callback::new(move |()| {
        done.try_set(true);
    });
    view! {
        <dialog node_ref=dialog class="login-gate admin" aria-labelledby="passkey-prompt-title" on:close=move |_| close()>
            <h2 id="passkey-prompt-title">{tr("Einfacher anmelden mit Passkey", "Sign in more easily with a passkey")}</h2>
            <div class="login-gate__form">
                <p class="muted">
                    {tr("Leg einen Passkey an: Dann meldest du dich mit Face ID, Fingerabdruck oder PIN an, ohne Benutzername ", "Create a passkey: then you sign in with Face ID, fingerprint or PIN, without username ")}
                    {tr("und Passwort. Hast du dich dreimal damit angemeldet, entfernt die App dein Passwort.", "and password. Once you have signed in with it three times, the app removes your password.")}
                </p>
                {add_passkey_form(app(), known, finished)}
                <div class="button-row">
                    <button type="button" class="button button--ghost" on:click=move |_| close()>
                        {move || if done.get() { tr("Schliessen", "Close") } else { tr("Später", "Later") }}
                    </button>
                </div>
            </div>
        </dialog>
    }
}
