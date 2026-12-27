//! The account's settings (at `#einstellungen`, see `account_pages`): show or renew
//! the recovery key, a new password, a new username, passkeys. Each asks for
//! the password or a passkey (only removing a passkey does not): the device
//! keeps the account's key, and someone who picks up an unlocked phone should
//! not get the recovery key.

use leptos::prelude::*;
use leptos::task::spawn_local;
use spaces_core::account::{MAX_USERNAME, new_password_problem};
use spaces_core::dates::format_swiss_date;
use spaces_core::lang::tr;
use spaces_core::passkey::{KnownPasskey, MAX_LABEL};
use spaces_core::trf;

use crate::account::{
    Confirmed, Ways, check, create_passkey, delete_passkey, drop_password, has_unsent_changes, key_is_saved,
    key_to_save, new_recovery_key, reveal_recovery_key, set_new_password, set_new_username, sign_out, signed_in_user,
    ways,
};
use crate::browser::{confirm, copy_to_clipboard, window};
use crate::components::start::password_hint;
use crate::config::SpaceApp;
use crate::passkey;
use crate::pictures::OwnPicture;
use crate::state::path_only;

pub(super) fn password_input(
    value: RwSignal<String>,
    label: &'static str,
    autocomplete: &'static str,
) -> impl IntoView {
    view! {
        <label class="field">
            <span class="field__label">{label}</span>
            <input type="password" autocomplete=autocomplete
                prop:value=move || value.get() on:input=move |ev| value.set(event_target_value(&ev)) />
        </label>
    }
}

/// What opens the account, once read; while unknown (offline, or the access
/// ended) forms offer both.
pub(super) type Known = RwSignal<Option<Ways>>;

fn has_password(known: Known) -> bool {
    known.with(|w| w.as_ref().is_none_or(|w| w.password))
}

fn has_passkey(known: Known) -> bool {
    passkey::supported() && known.with(|w| w.as_ref().is_none_or(|w| !w.passkeys.is_empty()))
}

/// The field for the password, if the account has one.
pub(super) fn password_field(known: Known, password: RwSignal<String>) -> impl IntoView {
    move || {
        has_password(known).then(|| password_input(password, tr("Dein Passwort", "Your password"), "current-password"))
    }
}

/// The buttons of a form that asks who is there: one sends the form with the
/// password, one asks for a passkey instead.
pub(super) fn confirm_buttons(
    known: Known,
    password: RwSignal<String>,
    busy: RwSignal<bool>,
    action: &'static str,
    with_passkey: impl Fn() + Copy + Send + Sync + 'static,
) -> impl IntoView {
    view! {
        <div class="button-row">
            <Show when=move || has_password(known)>
                <button type="submit" class="button" disabled=move || busy.get() || password.with(String::is_empty)>
                    {move || if busy.get() { tr("Einen Moment …", "One moment …") } else { action }}
                </button>
            </Show>
            <Show when=move || has_passkey(known)>
                <button type="button" class="button" on:click=move |_| with_passkey() disabled=move || busy.get()>
                    {move || if has_password(known) { tr("Mit Passkey", "With passkey").to_owned() } else { trf!("{action} (mit Passkey)", "{action} (with passkey)") }}
                </button>
            </Show>
        </div>
    }
}

fn messages(error: RwSignal<Option<String>>, success: RwSignal<Option<String>>) -> impl IntoView {
    view! {
        {move || error.get().map(|e| view! { <p class="banner banner--error" role="alert">{e}</p> })}
        {move || success.get().map(|s| view! { <p class="banner" role="status">{s}</p> })}
    }
}

/// The recovery key, to copy.
pub(super) fn recovery_key_view(key: String) -> impl IntoView {
    let copied = RwSignal::new(false);
    let text = key.clone();
    let copy = move |_| {
        let key = text.clone();
        spawn_local(async move {
            copied.try_set(copy_to_clipboard(&key).await);
        });
    };
    view! {
        <p class="recovery-key" aria-label=tr("Wiederherstellungsschlüssel", "Recovery key")>{key}</p>
        <div>
            <button type="button" class="button" on:click=copy>
                {move || if copied.get() { tr("Kopiert ✓", "Copied ✓") } else { tr("Kopieren", "Copy") }}
            </button>
        </div>
    }
}

/// Show the recovery key, or make a new one.
fn recovery_card(app: &'static SpaceApp, known: Known) -> impl IntoView {
    let password = RwSignal::new(String::new());
    let shown = RwSignal::new(None::<String>);
    let busy = RwSignal::new(false);
    let error = RwSignal::new(None::<String>);
    let success = RwSignal::new(None::<String>);
    let run = move |renew: bool, secret: Option<String>| {
        if busy.get_untracked() {
            return;
        }
        if renew
            && !confirm(tr(
                "Einen neuen Wiederherstellungsschlüssel erzeugen? Der bisherige gilt dann nicht mehr – schreib den neuen auf.",
                "Create a new recovery key? The current one will no longer be valid – write down the new one.",
            ))
        {
            return;
        }
        busy.set(true);
        error.set(None);
        success.set(None);
        spawn_local(async move {
            let result = async {
                let confirmed = Confirmed::with(secret).await?;
                if renew { new_recovery_key(app, &confirmed).await } else { reveal_recovery_key(app, &confirmed).await }
            };
            let result = result.await;
            busy.try_set(false);
            match result {
                Ok(key) => {
                    shown.try_set(Some(key));
                    password.try_set(String::new());
                    if renew {
                        success.try_set(Some(
                            tr(
                                "Neuer Wiederherstellungsschlüssel gespeichert. Der alte gilt nicht mehr.",
                                "New recovery key saved. The old one is no longer valid.",
                            )
                            .into(),
                        ));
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
        if !password.with_untracked(String::is_empty) {
            run(false, Some(password.get_untracked()));
        }
    };
    view! {
        <form class="card stack" on:submit=submit>
            <h2>{tr("Wiederherstellungsschlüssel", "Recovery key")}</h2>
            <p class="muted">
                {tr("Kommst du weder mit Passwort noch mit Passkey ins Konto, legst du mit diesem Schlüssel einen neuen Passkey an. ", "If you cannot get into your account with either password or passkey, you create a new passkey with this key. ")}
                {tr("Öffne dafür deinen Zugangslink und wähle «Wiederherstellen». ", "To do so, open your access link and choose “Restore”. ")}
                {tr("Schreib ihn am besten auf Papier, damit er nicht zusammen mit deinem Passwortmanager verloren geht. Wer ihn ", "It is best to write it on paper, so that it is not lost together with your password manager. Whoever has it ")}
                {tr("hat, kommt in dein Konto – gib ihn niemandem. Verlierst du alles davon, sind deine Bereiche verloren.", "can get into your account – give it to nobody. If you lose all of these, your spaces are lost.")}
            </p>
            {password_field(known, password)}
            {confirm_buttons(known, password, busy, tr("Anzeigen", "Show"), move || run(false, None))}
            {move || shown.get().map(|key| view! {
                <div class="stack">
                    {recovery_key_view(key)}
                    <div class="button-row">
                        <button type="button" class="button button--ghost" on:click=move |_| shown.set(None)>{tr("Verbergen", "Hide")}</button>
                    </div>
                </div>
            })}
            <button type="button" class="link-button" disabled=move || busy.get() on:click=move |_| {
                let secret = password.get_untracked();
                match (secret.is_empty(), untrack(|| has_passkey(known))) {
                    (false, _) => run(true, Some(secret)),
                    (true, true) => run(true, None),
                    (true, false) => error.set(Some(tr("Gib zuerst dein Passwort ein.", "Enter your password first.").into())),
                }
            }>{tr("Neuen Schlüssel erzeugen …", "Create new key …")}</button>
            {messages(error, success)}
        </form>
    }
}

/// A new password; nothing for an account without, which gets none anymore.
fn password_card(app: &'static SpaceApp, known: Known, refresh: Callback<()>) -> impl IntoView {
    let current = RwSignal::new(String::new());
    let new = RwSignal::new(String::new());
    let repeat = RwSignal::new(String::new());
    let busy = RwSignal::new(false);
    let error = RwSignal::new(None::<String>);
    let success = RwSignal::new(None::<String>);
    let problem = move || new.with(|p| new_password_problem(p, &signed_in_user().unwrap_or_default()));
    let too_short = move || problem().is_some();
    let mismatch = move || repeat.with(|r| !r.is_empty() && *r != new.get());
    let ready = move || !too_short() && new.get() == repeat.get();
    let run = move |old: Option<String>| {
        if !untrack(ready) || busy.get_untracked() {
            return;
        }
        busy.set(true);
        error.set(None);
        success.set(None);
        let next = new.get_untracked();
        spawn_local(async move {
            let result = async { set_new_password(app, &Confirmed::with(old).await?, &next).await };
            let result = result.await;
            busy.try_set(false);
            match result {
                Ok(()) => {
                    for field in [current, new, repeat] {
                        field.try_set(String::new());
                    }
                    success.try_set(Some(
                        tr("Neues Passwort gespeichert. Deine anderen Geräte bleiben angemeldet; beim nächsten Anmelden gilt das neue.", "New password saved. Your other devices stay signed in; the new one applies the next time you sign in.")
                            .into(),
                    ));
                    refresh.run(());
                }
                Err(e) => {
                    error.try_set(Some(e.to_string()));
                }
            }
        });
    };
    view! {
        <form class="card stack" on:submit=move |ev| {
            ev.prevent_default();
            if !current.with_untracked(String::is_empty) {
                run(Some(current.get_untracked()));
            }
        }>
            <h2>{tr("Passwort ändern", "Change password")}</h2>
            {password_input(current, tr("Aktuelles Passwort", "Current password"), "current-password")}
            <label class="field" class:field--invalid=move || !new.with(String::is_empty) && too_short()>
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
            <div class="button-row">
                <button type="submit" class="button"
                    disabled=move || busy.get() || !ready() || current.with(String::is_empty)>
                    {move || if busy.get() { tr("Speichere …", "Saving …") } else { tr("Passwort ändern", "Change password") }}
                </button>
                <Show when=move || has_passkey(known)>
                    <button type="button" class="button" on:click=move |_| run(None) disabled=move || busy.get() || !ready()>
                        {tr("Mit Passkey bestätigen", "Confirm with passkey")}
                    </button>
                </Show>
            </div>
            {messages(error, success)}
        </form>
    }
}

/// A new passkey: first the password or another passkey, then a second tap
/// that opens the browser's dialog (Safari only shows it right after one).
/// `done` once it is saved.
pub(super) fn add_passkey_form(app: &'static SpaceApp, known: Known, done: Callback<()>) -> impl IntoView {
    let password = RwSignal::new(String::new());
    let label = RwSignal::new(passkey::device_name().to_owned());
    let confirmed = RwSignal::new(None::<Confirmed>);
    let busy = RwSignal::new(false);
    let error = RwSignal::new(None::<String>);
    let success = RwSignal::new(None::<String>);
    let checked = move || confirmed.with(Option::is_some);
    let start = move || {
        busy.set(true);
        error.set(None);
        success.set(None);
    };
    let confirm_first = move |secret: Option<String>| {
        if busy.get_untracked() {
            return;
        }
        start();
        spawn_local(async move {
            let result = async {
                let confirmed = Confirmed::with(secret).await?;
                check(app, &confirmed).await.map(|()| confirmed)
            };
            let result = result.await;
            busy.try_set(false);
            match result {
                Ok(proven) => {
                    confirmed.try_set(Some(proven));
                }
                Err(e) => {
                    error.try_set(Some(e.to_string()));
                }
            }
        });
    };
    let create = move |proven: Confirmed| {
        start();
        let name = label.get_untracked();
        spawn_local(async move {
            let result = create_passkey(app, &proven, &name).await;
            busy.try_set(false);
            match result {
                Ok(()) => {
                    confirmed.try_set(None);
                    password.try_set(String::new());
                    success.try_set(Some(
                        tr(
                            "Passkey gespeichert. In ein paar Minuten kannst du dich damit anmelden.",
                            "Passkey saved. You can sign in with it in a few minutes.",
                        )
                        .into(),
                    ));
                    done.run(());
                }
                Err(e) => {
                    error.try_set(Some(e.to_string()));
                }
            }
        });
    };
    let submit = move |ev: leptos::ev::SubmitEvent| {
        ev.prevent_default();
        match confirmed.get_untracked() {
            _ if busy.get_untracked() => {}
            Some(proven) => create(proven),
            None if password.with_untracked(String::is_empty) => {}
            None => confirm_first(Some(password.get_untracked())),
        }
    };
    let cancel = move |_| {
        confirmed.set(None);
        password.set(String::new());
        error.set(None);
    };
    if !passkey::supported() {
        return view! { <p class="muted">{tr("Dieser Browser kann keine Passkeys anlegen.", "This browser cannot create passkeys.")}</p> }.into_any();
    }
    view! {
        <form class="stack" on:submit=submit>
            <Show when=checked fallback=move || view! {
                {password_field(known, password)}
                {confirm_buttons(known, password, busy, tr("Passkey hinzufügen", "Add passkey"), move || confirm_first(None))}
            }>
                <label class="field">
                    <span class="field__label">{tr("Name für den Passkey", "Name for the passkey")}</span>
                    <input autocomplete="off" maxlength=MAX_LABEL.to_string()
                        prop:value=move || label.get() on:input=move |ev| label.set(event_target_value(&ev)) />
                    <span class="field__hint">{tr("Damit du ihn wiedererkennst, z. B. das Gerät oder der Passwortmanager.", "So that you recognise it, e.g. the device or the password manager.")}</span>
                </label>
                <div class="button-row">
                    <button type="submit" class="button button--primary" disabled=move || busy.get()>
                        {move || if busy.get() { tr("Einen Moment …", "One moment …") } else { tr("Passkey erstellen", "Create passkey") }}
                    </button>
                    <button type="button" class="button button--ghost" on:click=cancel
                        disabled=move || busy.get()>{tr("Abbrechen", "Cancel")}</button>
                </div>
            </Show>
            {messages(error, success)}
        </form>
    }
    .into_any()
}

/// The recovery key after the password went. `done` once the person says it is saved.
pub(super) fn save_key_view(key: String, done: Callback<()>) -> impl IntoView {
    view! {
        <p class="muted">
            {tr("Dein Passkey funktioniert, darum hat dein Konto jetzt kein Passwort mehr. Verlierst du deine Passkeys, kommst ", "Your passkey works, so your account no longer has a password. If you lose your passkeys, ")}
            {tr("du nur mit diesem Wiederherstellungsschlüssel wieder hinein. Schreib ihn am besten auf Papier und gib ihn ", "this recovery key is the only way back in. It is best to write it on paper and give it ")}
            {tr("niemandem. Unter «Konto» kannst du ihn wieder anzeigen.", "to nobody. You can show it again under “Account”.")}
        </p>
        {recovery_key_view(key)}
        <div>
            <button type="button" class="button button--primary" on:click=move |_| { key_is_saved(); done.run(()); }>
                {tr("Ich habe ihn gespeichert", "I have saved it")}
            </button>
        </div>
    }
}

/// Doing without the password at once, after asking for a passkey; then the recovery key.
fn drop_password_view(app: &'static SpaceApp, known: Known, refresh: Callback<()>) -> impl IntoView {
    let busy = RwSignal::new(false);
    let error = RwSignal::new(None::<String>);
    let key = RwSignal::new(None::<String>);
    let run = move |_| {
        if busy.get_untracked()
            || !confirm(tr(
                "Das Passwort entfernen? Danach meldest du dich nur noch mit dem Passkey an, ein Zurück zum Passwort gibt es \
                 nicht. Die App zeigt dir dann deinen Wiederherstellungsschlüssel zum Aufschreiben.",
                "Remove the password? After that you only sign in with the passkey, and there is no way back to the password. The app will then show you your recovery key to write down.",
            ))
        {
            return;
        }
        busy.set(true);
        error.set(None);
        spawn_local(async move {
            let result = drop_password(app).await;
            busy.try_set(false);
            match result {
                Ok(()) => {
                    key.try_set(key_to_save());
                    refresh.run(());
                }
                Err(e) => {
                    error.try_set(Some(e.to_string()));
                }
            }
        });
    };
    let can_drop = move || known.with(|w| w.as_ref().is_some_and(|w| w.password && !w.passkeys.is_empty()));
    view! {
        <Show when=move || can_drop() && key.with(Option::is_none)>
            <p class="muted">{tr("Nach der dritten Anmeldung mit einem Passkey entfernt die App dein Passwort von selbst.", "After the third time you sign in with a passkey, the app removes your password by itself.")}</p>
            <button type="button" class="link-button" on:click=run disabled=move || busy.get()>{tr("Passwort jetzt entfernen …", "Remove password now …")}</button>
        </Show>
        {move || error.get().map(|e| view! { <p class="banner banner--error" role="alert">{e}</p> })}
        {move || key.get().map(|k| save_key_view(k, Callback::new(move |()| key.set(None))))}
    }
}

/// The account's passkeys, a new one, and doing without the password.
fn passkey_card(app: &'static SpaceApp, known: Known, refresh: Callback<()>) -> impl IntoView {
    let busy = RwSignal::new(false);
    let error = RwSignal::new(None::<String>);
    let success = RwSignal::new(None::<String>);
    let remove = move |passkey: KnownPasskey| {
        if busy.get_untracked()
            || !confirm(&trf!(
                "Den Passkey «{}» entfernen? Damit kann man sich dann nicht mehr anmelden. Geräte, die angemeldet sind, \
                 bleiben es.",
                "Remove the passkey “{}”? It can then no longer be used to sign in. Devices that are signed in stay signed in.",
                passkey.label
            ))
        {
            return;
        }
        busy.set(true);
        error.set(None);
        success.set(None);
        spawn_local(async move {
            let result = delete_passkey(app, &passkey).await;
            busy.try_set(false);
            match result {
                Ok(()) => {
                    success.try_set(Some(
                        tr(
                            "Passkey entfernt. Steht er noch in deinem Passwortmanager, lösch ihn dort auch.",
                            "Passkey removed. If it is still in your password manager, delete it there, too.",
                        )
                        .into(),
                    ));
                    refresh.run(());
                }
                Err(e) => {
                    error.try_set(Some(e.to_string()));
                }
            }
        });
    };
    let list = move || known.with(|w| w.as_ref().map(|w| w.passkeys.clone()).unwrap_or_default());
    view! {
        <section class="card stack">
            <h2>{tr("Passkeys", "Passkeys")}</h2>
            <p class="muted">
                {tr("Mit einem Passkey meldest du dich mit Face ID, Fingerabdruck oder PIN an, ohne Benutzername und Passwort.", "With a passkey you sign in with Face ID, fingerprint or PIN, without username and password.")}
            </p>
            <For each=list key=|p| p.name.clone() children=move |passkey| {
                let day = passkey.created_at.get(..10).map(format_swiss_date).unwrap_or_default();
                let name = passkey.label.clone();
                view! {
                    <div class="passkey-row">
                        <span><strong>{name.clone()}</strong> " " <span class="muted">{trf!("seit {day}", "since {day}")}</span></span>
                        <button type="button" class="button button--ghost" aria-label=trf!("Passkey {name} entfernen", "Remove passkey {name}")
                            disabled=move || busy.get() on:click=move |_| remove(passkey.clone())>{tr("Entfernen", "Remove")}</button>
                    </div>
                }
            } />
            {messages(error, success)}
            {add_passkey_form(app, known, refresh)}
            {drop_password_view(app, known, refresh)}
        </section>
    }
}

fn username_card(app: &'static SpaceApp, known: Known, user: RwSignal<Option<String>>) -> impl IntoView {
    let name = RwSignal::new(String::new());
    let password = RwSignal::new(String::new());
    let busy = RwSignal::new(false);
    let error = RwSignal::new(None::<String>);
    let success = RwSignal::new(None::<String>);
    let ready = move || !name.with(|n| n.trim().is_empty());
    let run = move |secret: Option<String>| {
        if !untrack(ready) || busy.get_untracked() {
            return;
        }
        busy.set(true);
        error.set(None);
        success.set(None);
        let next = name.get_untracked();
        spawn_local(async move {
            let result = async { set_new_username(app, &Confirmed::with(secret).await?, &next).await };
            let result = result.await;
            busy.try_set(false);
            match result {
                Ok(username) => {
                    name.try_set(String::new());
                    password.try_set(String::new());
                    success.try_set(Some(trf!("Du heisst jetzt «{username}».", "Your name is now “{username}”.")));
                    user.try_set(Some(username));
                }
                Err(e) => {
                    error.try_set(Some(e.to_string()));
                }
            }
        });
    };
    view! {
        <form class="card stack" on:submit=move |ev| {
            ev.prevent_default();
            if !password.with_untracked(String::is_empty) {
                run(Some(password.get_untracked()));
            }
        }>
            <h2>{tr("Benutzername ändern", "Change username")}</h2>
            <p class="muted">
                {tr("Der Benutzername steht im Verlauf bei deinen Änderungen und in der Liste, wer bei einem Bereich dabei ", "The username is shown in the history next to your changes and in the list of members of a ")}
                {tr("ist. Frühere Änderungen behalten den alten Namen. Deine anderen Geräte finden das Konto von selbst wieder.", "space. Earlier changes keep the old name. Your other devices find the account again by themselves.")}
            </p>
            <label class="field">
                <span class="field__label">{tr("Neuer Benutzername", "New username")}</span>
                <input autocomplete="username" autocapitalize="none" spellcheck="false" maxlength=MAX_USERNAME.to_string()
                    prop:value=move || name.get() on:input=move |ev| name.set(event_target_value(&ev)) />
                <span class="field__hint">{tr("Kleinbuchstaben, Ziffern, Punkt oder Bindestrich.", "Lower case letters, digits, dots or hyphens.")}</span>
            </label>
            {password_field(known, password)}
            // With a password it takes the password: its login has to be made anew.
            <div>
                <Show when=move || has_password(known) fallback=move || view! {
                    <button type="button" class="button" on:click=move |_| run(None) disabled=move || busy.get() || !ready()>
                        {tr("Benutzername ändern (mit Passkey)", "Change username (with passkey)")}
                    </button>
                }>
                    <button type="submit" class="button"
                        disabled=move || busy.get() || !ready() || password.with(String::is_empty)>
                        {move || if busy.get() { tr("Speichere …", "Saving …") } else { tr("Benutzername ändern", "Change username") }}
                    </button>
                </Show>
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
    let known: Known = RwSignal::new(None);
    let refresh = Callback::new(move |()| {
        spawn_local(async move {
            known.try_set(ways(app).await);
        });
    });
    refresh.run(());
    user.get_untracked().is_some().then(|| {
        view! {
            <section class="card stack">
                <h2>{tr("Dein Konto", "Your account")}</h2>
                <p class="muted">{tr("Angemeldet als ", "Signed in as ")} <strong>{move || user.get()}</strong> "."</p>
                <OwnPicture name=Signal::derive(move || user.get().unwrap_or_default()) />
            </section>
            {username_card(app, known, user)}
            {passkey_card(app, known, refresh)}
            <Show when=move || has_password(known)>{password_card(app, known, refresh)}</Show>
            {recovery_card(app, known)}
        }
    })
}

/// Signing out on this device; nothing while nobody is signed in.
#[component]
pub fn SignOutCard() -> impl IntoView {
    let leave = move |_| {
        if !confirm(tr(
            "Auf diesem Gerät abmelden? Es vergisst deinen Zugang und die Schlüssel deiner Bereiche, in allen Apps. \
             Zum Anmelden brauchst du wieder deinen Passkey oder Benutzername und Passwort.",
            "Sign out on this device? It forgets your access and the keys of your spaces, in all apps. To sign in you need your passkey again, or username and password.",
        )) {
            return;
        }
        spawn_local(async move {
            let unsent = has_unsent_changes().await;
            if unsent
                && !confirm(tr(
                    "Auf diesem Gerät gibt es Änderungen, die noch nicht gesendet sind. Beim Abmelden gehen sie \
                     verloren. Trotzdem abmelden?",
                    "There are changes on this device that have not been sent yet. They will be lost if you sign out. Sign out anyway?",
                ))
            {
                return;
            }
            sign_out().await;
            let _ = window().location().replace(&path_only());
        });
    };
    signed_in_user().is_some().then(|| {
        view! {
            <section class="card stack">
                <h2>{tr("Abmelden", "Sign out")}</h2>
                <p class="muted">{tr("Dieses Gerät vergisst dann deinen Zugang. Deine Daten bleiben online erhalten.", "This device then forgets your access. Your data stays online.")}</p>
                <div>
                    <button type="button" class="button" on:click=leave>{tr("Auf diesem Gerät abmelden", "Sign out on this device")}</button>
                </div>
            </section>
        }
    })
}
