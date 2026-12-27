//! Everyone signs in with username and password. An account from before that
//! cannot do so on a new device yet confirms its password once, in a dialog
//! over the page that stays until it is done; a password that is easy to guess
//! is replaced there.

use leptos::html;
use leptos::prelude::*;
use leptos::task::spawn_local;
use spaces_core::account::{new_password_problem, weak_password};
use spaces_core::lang::tr;

use super::passkey_prompt::PasskeyPrompt;
use super::settings::password_input;
use super::start::password_hint;
use crate::account::{Confirmed, has_login, recover_with, set_new_password, signed_in_user, turn_on_login};
use crate::browser::window;
use crate::config::app;
use crate::mode::is_online;

/// Set while someone without password and recovery key goes on, until the tab is closed.
const SKIPPED_KEY: &str = "spaces:login-gate-skipped";

fn skipped() -> bool {
    window().session_storage().ok().flatten().and_then(|s| s.get_item(SKIPPED_KEY).ok().flatten()).is_some()
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Step {
    /// The password as it is, if it is hard enough to guess.
    Confirm,
    /// It is not: a new one.
    Renew,
    /// Forgotten: a new one with the recovery key.
    Recover,
    Done,
}

/// Next to the page's content. Shows nothing while nobody is signed in, once
/// the account is ready, or while that is unknown (offline). `only_online`: an
/// app that works with files on this device needs no account.
#[component]
pub fn LoginGate(#[prop(optional)] only_online: bool) -> impl IntoView {
    let open = RwSignal::new(false);
    let settled = RwSignal::new(false);
    if signed_in_user().is_some() && !skipped() && (!only_online || is_online()) {
        spawn_local(async move {
            match has_login(app()).await {
                Some(false) => open.try_set(true),
                Some(true) => settled.try_set(true),
                None => None,
            };
        });
    }
    view! {
        {move || open.get().then(|| login_dialog(open))}
        {move || settled.get().then(|| view! { <PasskeyPrompt /> })}
    }
}

fn login_dialog(open: RwSignal<bool>) -> impl IntoView {
    let user = signed_in_user().unwrap_or_default();
    let name = StoredValue::new(user.clone());
    let step = RwSignal::new(Step::Confirm);
    let current = RwSignal::new(String::new());
    let recovery_key = RwSignal::new(String::new());
    let new = RwSignal::new(String::new());
    let repeat = RwSignal::new(String::new());
    let busy = RwSignal::new(false);
    let error = RwSignal::new(None::<String>);

    let dialog = NodeRef::<html::Dialog>::new();
    let show = move || {
        if let Some(dialog) = dialog.get()
            && !dialog.open()
        {
            let _ = dialog.show_modal();
        }
    };
    Effect::new(move |_| show());

    let choosing = move || matches!(step.get(), Step::Renew | Step::Recover);
    let problem = move || new.with(|p| new_password_problem(p, &name.get_value()));
    let mismatch = move || repeat.with(|r| !r.is_empty() && *r != new.get());
    let ready = move || {
        let proven = match step.get() {
            Step::Recover => !recovery_key.with(|k| k.trim().is_empty()),
            _ => !current.with(String::is_empty),
        };
        proven && (!choosing() || (problem().is_none() && new.get() == repeat.get()))
    };
    let submit = move |ev: leptos::ev::SubmitEvent| {
        ev.prevent_default();
        if busy.get_untracked() || !untrack(ready) {
            return;
        }
        error.set(None);
        let (now, old, next) = (step.get_untracked(), current.get_untracked(), new.get_untracked());
        let code = recovery_key.get_untracked();
        busy.set(true);
        spawn_local(async move {
            let result = match now {
                Step::Renew => set_new_password(app(), &Confirmed::Password(old), &next).await,
                Step::Recover => recover_with(&name.get_value(), &code, &next).await.map(|_| ()),
                _ => turn_on_login(app(), &old).await,
            };
            busy.try_set(false);
            match result {
                Ok(()) => {
                    for field in [current, recovery_key, new, repeat] {
                        field.try_set(String::new());
                    }
                    step.try_set(Step::Done);
                }
                // The password is right, but has to be replaced.
                Err(e) if e.to_string() == weak_password() => {
                    step.try_set(Step::Renew);
                }
                Err(e) => {
                    error.try_set(Some(e.to_string()));
                }
            }
        });
    };
    let forgot = move |_| {
        error.set(None);
        step.update(|s| *s = if *s == Step::Recover { Step::Confirm } else { Step::Recover });
    };
    let skip = move |_| {
        if let Ok(Some(storage)) = window().session_storage() {
            let _ = storage.set_item(SKIPPED_KEY, "1");
        }
        open.set(false);
    };

    let form = move || {
        view! {
            <form class="login-gate__form" on:submit=submit>
                <p class="muted">
                    {move || match step.get() {
                        Step::Renew => tr("Dein bisheriges Passwort ist zu leicht zu erraten. Wähl ein neues; es gilt ab jetzt in \
                            allen Apps.", "Your current password is too easy to guess. Choose a new one; it applies to all apps from now on."),
                        Step::Recover => tr("Mit deinem Wiederherstellungsschlüssel setzt du ein neues Passwort.", "Set a new password with your recovery key."),
                        _ => tr("Gib einmal dein Passwort ein, damit du dich auf jedem Gerät mit Benutzername und Passwort \
                            anmelden kannst, ohne Zugangslink.", "Enter your password once so that you can sign in on every device with username and password, without an access link."),
                    }}
                </p>
                // Tells password managers which account it is.
                <label class="field">
                    <span class="field__label">{tr("Benutzername", "Username")}</span>
                    <input autocomplete="username" readonly tabindex="-1" prop:value=name.get_value() />
                </label>
                <Show when=move || step.get() != Step::Recover fallback=move || view! {
                    <label class="field">
                        <span class="field__label">{tr("Wiederherstellungsschlüssel", "Recovery key")}</span>
                        <input autocomplete="off" autocapitalize="characters" spellcheck="false" placeholder="XXXX-XXXX-…"
                            prop:value=move || recovery_key.get()
                            on:input=move |ev| recovery_key.set(event_target_value(&ev)) />
                    </label>
                }>
                    {move || {
                        let label = if step.get() == Step::Renew { tr("Bisheriges Passwort", "Current password") } else { tr("Passwort", "Password") };
                        password_input(current, label, "current-password")
                    }}
                </Show>
                <Show when=choosing>
                    <label class="field" class:field--invalid=move || !new.with(String::is_empty) && problem().is_some()>
                        <span class="field__label">{tr("Neues Passwort", "New password")}</span>
                        <input type="password" autocomplete="new-password"
                            prop:value=move || new.get() on:input=move |ev| new.set(event_target_value(&ev)) />
                        {move || match problem() {
                            Some(p) if !new.with(String::is_empty) => view! { <span class="field__error">{p}</span> }.into_any(),
                            _ => view! { <span class="field__hint">{password_hint()}</span> }.into_any(),
                        }}
                    </label>
                    <label class="field" class:field--invalid=mismatch>
                        <span class="field__label">{tr("Neues Passwort wiederholen", "Repeat new password")}</span>
                        <input type="password" autocomplete="new-password"
                            prop:value=move || repeat.get() on:input=move |ev| repeat.set(event_target_value(&ev)) />
                        <Show when=mismatch><span class="field__error">{tr("Stimmt nicht überein", "Does not match")}</span></Show>
                    </label>
                </Show>
                {move || error.get().map(|e| view! { <p class="banner banner--error" role="alert">{e}</p> })}
                <div class="button-row">
                    <button type="submit" class="button button--primary" disabled=move || busy.get() || !ready()>
                        {move || match step.get() {
                            _ if busy.get() => tr("Einen Moment …", "One moment …"),
                            Step::Confirm => tr("Bestätigen", "Confirm"),
                            _ => tr("Passwort speichern", "Save password"),
                        }}
                    </button>
                    <button type="button" class="button button--ghost" on:click=forgot disabled=move || busy.get()>
                        {move || if step.get() == Step::Recover { tr("Zurück", "Back") } else { tr("Passwort vergessen?", "Forgot your password?") }}
                    </button>
                </div>
                // Nobody loses their data over this: the device can still read it.
                <Show when=move || step.get() == Step::Recover>
                    <p class="muted">
                        {tr("Auch keinen Wiederherstellungsschlüssel? Dann lade deine Daten in den Einstellungen als Sicherungskopie ", "No recovery key either? Then download your data as a backup in the settings ")}
                        {tr("herunter, solange dieses Gerät angemeldet ist. ", "while this device is signed in. ")}
                        <button type="button" class="login-gate__skip" on:click=skip>{tr("Vorerst weiter", "Continue for now")}</button>
                    </p>
                </Show>
            </form>
        }
    };
    view! {
        <dialog node_ref=dialog class="login-gate admin" aria-labelledby="login-gate-title"
            on:cancel=move |ev: web_sys::Event| ev.prevent_default()
            // Browsers let a second Escape through.
            on:close=move |_| show()>
            <h2 id="login-gate-title">{move || match step.get() {
                Step::Confirm => tr("Passwort bestätigen", "Confirm password"),
                Step::Done => tr("Alles bereit", "All set"),
                _ => tr("Neues Passwort wählen", "Choose a new password"),
            }}</h2>
            <Show when=move || step.get() == Step::Done fallback=form>
                <p class="muted" role="status">
                    {tr("In ein paar Minuten kannst du dich auf jedem Gerät als ", "In a few minutes you can sign in on every device as ")} <strong>{name.get_value()}</strong>
                    {tr(" mit deinem Passwort anmelden.", " with your password.")}
                </p>
                <div class="button-row">
                    <button type="button" class="button button--primary" on:click=move |_| open.set(false)>{tr("Weiter", "Continue")}</button>
                </div>
            </Show>
        </dialog>
    }
}
