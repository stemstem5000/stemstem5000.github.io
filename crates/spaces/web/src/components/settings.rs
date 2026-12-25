//! The account's settings (at `#einstellungen`, see `account_pages`): show or renew
//! the recovery key, a new password, a new username, passkeys. Each asks for
//! the password (only removing a passkey does not): the device keeps the account's key, but not the password, and
//! someone who picks up an unlocked phone should not get the recovery key.

use leptos::prelude::*;
use leptos::task::spawn_local;
use spaces_core::account::{MAX_USERNAME, new_password_problem};
use spaces_core::dates::format_swiss_date;
use spaces_core::passkey::{KnownPasskey, MAX_LABEL};

use crate::account::{
    check_password, create_passkey, delete_passkey, new_recovery_key, passkeys, reveal_recovery_key, set_new_password,
    set_new_username, sign_out, signed_in_user,
};
use crate::components::start::password_hint;
use crate::browser::{confirm, copy_to_clipboard, window};
use crate::config::SpaceApp;
use crate::passkey;
use crate::state::path_only;

pub(super) fn password_input(value: RwSignal<String>, label: &'static str, autocomplete: &'static str) -> impl IntoView {
    view! {
        <label class="field">
            <span class="field__label">{label}</span>
            <input type="password" autocomplete=autocomplete
                prop:value=move || value.get() on:input=move |ev| value.set(event_target_value(&ev)) />
        </label>
    }
}

fn messages(error: RwSignal<Option<String>>, success: RwSignal<Option<String>>) -> impl IntoView {
    view! {
        {move || error.get().map(|e| view! { <p class="banner banner--error" role="alert">{e}</p> })}
        {move || success.get().map(|s| view! { <p class="banner" role="status">{s}</p> })}
    }
}

/// Show the recovery key, or make a new one.
fn recovery_card(app: &'static SpaceApp) -> impl IntoView {
    let password = RwSignal::new(String::new());
    let shown = RwSignal::new(None::<String>);
    let busy = RwSignal::new(false);
    let copied = RwSignal::new(false);
    let error = RwSignal::new(None::<String>);
    let success = RwSignal::new(None::<String>);
    let run = move |renew: bool| {
        if busy.get_untracked() || password.with_untracked(String::is_empty) {
            return;
        }
        if renew
            && !confirm(
                "Einen neuen Wiederherstellungsschlüssel erzeugen? Der bisherige gilt dann nicht mehr – schreib den neuen auf.",
            )
        {
            return;
        }
        busy.set(true);
        error.set(None);
        success.set(None);
        copied.set(false);
        let secret = password.get_untracked();
        spawn_local(async move {
            let result =
                if renew { new_recovery_key(app, &secret).await } else { reveal_recovery_key(app, &secret).await };
            busy.try_set(false);
            match result {
                Ok(key) => {
                    shown.try_set(Some(key));
                    password.try_set(String::new());
                    if renew {
                        success.try_set(Some("Neuer Wiederherstellungsschlüssel gespeichert. Der alte gilt nicht mehr.".into()));
                    }
                }
                Err(e) => {
                    error.try_set(Some(e.to_string()));
                }
            }
        });
    };
    let submit = move |ev: leptos::ev::SubmitEvent| {
        ev.prevent_default();
        run(false);
    };
    let copy = move |_| {
        let Some(key) = shown.get_untracked() else { return };
        spawn_local(async move {
            copied.try_set(copy_to_clipboard(&key).await);
        });
    };
    view! {
        <form class="card stack" on:submit=submit>
            <h2>"Wiederherstellungsschlüssel"</h2>
            <p class="muted">
                "Vergisst du dein Passwort, setzt du mit diesem Schlüssel ein neues (beim Anmelden: «Passwort vergessen?»). "
                "Schreib ihn auf Papier oder leg ihn im Passwortmanager ab, getrennt vom Passwort. Wer ihn hat, kommt "
                "in dein Konto – gib ihn niemandem. Ohne Passwort und ohne ihn sind deine Bereiche verloren."
            </p>
            {password_input(password, "Dein Passwort", "current-password")}
            <div class="button-row">
                <button type="submit" class="button" disabled=move || busy.get() || password.with(String::is_empty)>
                    {move || if busy.get() { "Einen Moment …" } else { "Anzeigen" }}
                </button>
                <button type="button" class="button button--ghost" on:click=move |_| run(true)
                    disabled=move || busy.get() || password.with(String::is_empty)>
                    "Neuen erzeugen …"
                </button>
            </div>
            {move || shown.get().map(|key| view! {
                <div class="stack">
                    <p class="recovery-key" aria-label="Wiederherstellungsschlüssel">{key}</p>
                    <div class="button-row">
                        <button type="button" class="button" on:click=copy>
                            {move || if copied.get() { "Kopiert ✓" } else { "Kopieren" }}
                        </button>
                        <button type="button" class="button button--ghost" on:click=move |_| shown.set(None)>"Verbergen"</button>
                    </div>
                </div>
            })}
            {messages(error, success)}
        </form>
    }
}

fn password_card(app: &'static SpaceApp) -> impl IntoView {
    let current = RwSignal::new(String::new());
    let new = RwSignal::new(String::new());
    let repeat = RwSignal::new(String::new());
    let busy = RwSignal::new(false);
    let error = RwSignal::new(None::<String>);
    let success = RwSignal::new(None::<String>);
    let problem = move || new.with(|p| new_password_problem(p, &signed_in_user().unwrap_or_default()));
    let too_short = move || problem().is_some();
    let mismatch = move || repeat.with(|r| !r.is_empty() && *r != new.get());
    let ready = move || !current.with(String::is_empty) && !too_short() && new.get() == repeat.get();
    let submit = move |ev: leptos::ev::SubmitEvent| {
        ev.prevent_default();
        if !ready() || busy.get_untracked() {
            return;
        }
        busy.set(true);
        error.set(None);
        success.set(None);
        let (old, next) = (current.get_untracked(), new.get_untracked());
        spawn_local(async move {
            let result = set_new_password(app, &old, &next).await;
            busy.try_set(false);
            match result {
                Ok(()) => {
                    for field in [current, new, repeat] {
                        field.try_set(String::new());
                    }
                    success.try_set(Some(
                        "Neues Passwort gespeichert. Deine anderen Geräte bleiben angemeldet; beim nächsten Anmelden gilt das neue."
                            .into(),
                    ));
                }
                Err(e) => {
                    error.try_set(Some(e.to_string()));
                }
            }
        });
    };
    view! {
        <form class="card stack" on:submit=submit>
            <h2>"Passwort ändern"</h2>
            {password_input(current, "Aktuelles Passwort", "current-password")}
            <label class="field" class:field--invalid=move || !new.with(String::is_empty) && too_short()>
                <span class="field__label">"Neues Passwort"</span>
                <input type="password" autocomplete="new-password"
                    prop:value=move || new.get() on:input=move |ev| new.set(event_target_value(&ev)) />
                {move || match problem() {
                    Some(p) if !new.with(String::is_empty) => view! { <span class="field__error">{p}</span> }.into_any(),
                    _ => view! { <span class="field__hint">{password_hint()}</span> }.into_any(),
                }}
            </label>
            <label class="field" class:field--invalid=mismatch>
                <span class="field__label">"Neues Passwort wiederholen"</span>
                <input type="password" autocomplete="new-password"
                    prop:value=move || repeat.get() on:input=move |ev| repeat.set(event_target_value(&ev)) />
                <Show when=mismatch><span class="field__error">"Stimmt nicht überein"</span></Show>
            </label>
            <div>
                <button type="submit" class="button" disabled=move || busy.get() || !ready()>
                    {move || if busy.get() { "Speichere …" } else { "Passwort ändern" }}
                </button>
            </div>
            {messages(error, success)}
        </form>
    }
}

/// The account's passkeys, and a new one: first the password, then a second
/// tap that opens the browser's dialog (Safari only shows it right after one).
fn passkey_card(app: &'static SpaceApp) -> impl IntoView {
    let list = RwSignal::new(Vec::<KnownPasskey>::new());
    let password = RwSignal::new(String::new());
    let label = RwSignal::new(passkey::device_name().to_owned());
    let checked = RwSignal::new(false);
    let busy = RwSignal::new(false);
    let error = RwSignal::new(None::<String>);
    let success = RwSignal::new(None::<String>);
    let refresh = move || {
        spawn_local(async move {
            if let Ok(found) = passkeys(app).await {
                list.try_set(found);
            }
        });
    };
    refresh();
    let start = move || {
        busy.set(true);
        error.set(None);
        success.set(None);
    };
    let submit = move |ev: leptos::ev::SubmitEvent| {
        ev.prevent_default();
        if busy.get_untracked() || password.with_untracked(String::is_empty) {
            return;
        }
        start();
        let (secret, name) = (password.get_untracked(), label.get_untracked());
        let create = checked.get_untracked();
        spawn_local(async move {
            let result =
                if create { create_passkey(app, &secret, &name).await } else { check_password(app, &secret).await };
            busy.try_set(false);
            match result {
                Ok(()) if create => {
                    checked.try_set(false);
                    password.try_set(String::new());
                    success.try_set(Some(
                        "Passkey gespeichert. In ein paar Minuten kannst du dich damit anmelden.".into(),
                    ));
                    refresh();
                }
                Ok(()) => {
                    checked.try_set(true);
                }
                Err(e) => {
                    error.try_set(Some(e.to_string()));
                }
            }
        });
    };
    let cancel = move |_| {
        checked.set(false);
        password.set(String::new());
        error.set(None);
    };
    let remove = move |known: KnownPasskey| {
        if busy.get_untracked()
            || !confirm(&format!(
                "Den Passkey «{}» entfernen? Damit kann man sich dann nicht mehr anmelden. Geräte, die angemeldet sind, \
                 bleiben es.",
                known.label
            ))
        {
            return;
        }
        start();
        spawn_local(async move {
            let result = delete_passkey(app, &known).await;
            busy.try_set(false);
            match result {
                Ok(()) => {
                    success.try_set(Some(
                        "Passkey entfernt. Steht er noch in deinem Passwortmanager, lösch ihn dort auch.".into(),
                    ));
                    refresh();
                }
                Err(e) => {
                    error.try_set(Some(e.to_string()));
                }
            }
        });
    };
    view! {
        <form class="card stack" on:submit=submit>
            <h2>"Passkeys"</h2>
            <p class="muted">
                "Mit einem Passkey meldest du dich mit Face ID, Fingerabdruck oder PIN an, ohne Benutzername und "
                "Passwort. Dein Passwort gilt weiterhin."
            </p>
            <For each=move || list.get() key=|p| p.name.clone() children=move |known| {
                let day = known.created_at.get(..10).map(format_swiss_date).unwrap_or_default();
                let name = known.label.clone();
                view! {
                    <div class="passkey-row">
                        <span><strong>{name.clone()}</strong> " " <span class="muted">{format!("seit {day}")}</span></span>
                        <button type="button" class="button button--ghost" aria-label=format!("Passkey {name} entfernen")
                            disabled=move || busy.get() on:click=move |_| remove(known.clone())>"Entfernen"</button>
                    </div>
                }
            } />
            {if passkey::supported() {
                view! {
                    <Show when=move || checked.get() fallback=move || password_input(password, "Dein Passwort", "current-password")>
                        <label class="field">
                            <span class="field__label">"Name für den Passkey"</span>
                            <input autocomplete="off" maxlength=MAX_LABEL.to_string()
                                prop:value=move || label.get() on:input=move |ev| label.set(event_target_value(&ev)) />
                            <span class="field__hint">"Damit du ihn wiedererkennst, z. B. das Gerät oder der Passwortmanager."</span>
                        </label>
                    </Show>
                    <div class="button-row">
                        <button type="submit" class="button" disabled=move || busy.get() || password.with(String::is_empty)>
                            {move || match (busy.get(), checked.get()) {
                                (true, _) => "Einen Moment …",
                                (_, true) => "Passkey erstellen",
                                _ => "Passkey hinzufügen",
                            }}
                        </button>
                        <Show when=move || checked.get()>
                            <button type="button" class="button button--ghost" on:click=cancel
                                disabled=move || busy.get()>"Abbrechen"</button>
                        </Show>
                    </div>
                }
                .into_any()
            } else {
                view! { <p class="muted">"Dieser Browser kann keine Passkeys anlegen."</p> }.into_any()
            }}
            {messages(error, success)}
        </form>
    }
}

fn username_card(app: &'static SpaceApp, user: RwSignal<Option<String>>) -> impl IntoView {
    let name = RwSignal::new(String::new());
    let password = RwSignal::new(String::new());
    let busy = RwSignal::new(false);
    let error = RwSignal::new(None::<String>);
    let success = RwSignal::new(None::<String>);
    let ready = move || !name.with(|n| n.trim().is_empty()) && !password.with(String::is_empty);
    let submit = move |ev: leptos::ev::SubmitEvent| {
        ev.prevent_default();
        if !ready() || busy.get_untracked() {
            return;
        }
        busy.set(true);
        error.set(None);
        success.set(None);
        let (next, secret) = (name.get_untracked(), password.get_untracked());
        spawn_local(async move {
            let result = set_new_username(app, &secret, &next).await;
            busy.try_set(false);
            match result {
                Ok(username) => {
                    name.try_set(String::new());
                    password.try_set(String::new());
                    success.try_set(Some(format!("Du heisst jetzt «{username}».")));
                    user.try_set(Some(username));
                }
                Err(e) => {
                    error.try_set(Some(e.to_string()));
                }
            }
        });
    };
    view! {
        <form class="card stack" on:submit=submit>
            <h2>"Benutzername ändern"</h2>
            <p class="muted">
                "Der Benutzername steht im Verlauf bei deinen Änderungen und in der Liste, wer bei einem Bereich dabei "
                "ist. Frühere Änderungen behalten den alten Namen. Deine anderen Geräte finden das Konto von selbst wieder."
            </p>
            <label class="field">
                <span class="field__label">"Neuer Benutzername"</span>
                <input autocomplete="username" autocapitalize="none" spellcheck="false" maxlength=MAX_USERNAME.to_string()
                    prop:value=move || name.get() on:input=move |ev| name.set(event_target_value(&ev)) />
                <span class="field__hint">"Kleinbuchstaben, Ziffern, Punkt oder Bindestrich."</span>
            </label>
            {password_input(password, "Dein Passwort", "current-password")}
            <div>
                <button type="submit" class="button" disabled=move || busy.get() || !ready()>
                    {move || if busy.get() { "Speichere …" } else { "Benutzername ändern" }}
                </button>
            </div>
            {messages(error, success)}
        </form>
    }
}

/// The signed-in person's account, from what is needed most to what is needed
/// least; nothing while nobody is signed in.
#[component]
pub fn AccountSettings(app: &'static SpaceApp) -> impl IntoView {
    let user = RwSignal::new(signed_in_user());
    user.get_untracked().is_some().then(|| {
        view! {
            <section class="card stack">
                <h2>"Dein Konto"</h2>
                <p class="muted">"Angemeldet als " <strong>{move || user.get()}</strong> "."</p>
            </section>
            {username_card(app, user)}
            {passkey_card(app)}
            {password_card(app)}
            {recovery_card(app)}
        }
    })
}

/// Signing out on this device; nothing while nobody is signed in.
#[component]
pub fn SignOutCard() -> impl IntoView {
    let leave = move |_| {
        if !confirm(
            "Auf diesem Gerät abmelden? Es vergisst deinen Zugang und die Schlüssel deiner Bereiche, in allen Apps. \
             Zum Anmelden brauchst du wieder deinen Passkey oder Benutzername und Passwort.",
        ) {
            return;
        }
        spawn_local(async move {
            sign_out().await;
            let _ = window().location().replace(&path_only());
        });
    };
    signed_in_user().is_some().then(|| {
        view! {
            <section class="card stack">
                <h2>"Abmelden"</h2>
                <p class="muted">"Dieses Gerät vergisst dann deinen Zugang. Deine Daten bleiben online erhalten."</p>
                <div>
                    <button type="button" class="button" on:click=leave>"Auf diesem Gerät abmelden"</button>
                </div>
            </section>
        }
    })
}
