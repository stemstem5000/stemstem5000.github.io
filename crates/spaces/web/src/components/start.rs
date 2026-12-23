//! The online part of an app's start page. Without access: pasting the
//! person's access link, or asking for one. With it but not signed in:
//! creating the account, or signing in. Signed in: the account's spaces,
//! creating a new one, the invitations that wait.

use leptos::prelude::*;
use leptos::task::spawn_local;
use spaces_core::account::{MAX_USERNAME, new_password_problem};
use spaces_core::crypto::{new_random_key, random_key_params};
use spaces_core::device::KnownSpace;
use spaces_core::links::{
    DeviceAccess, MAX_REQUEST_MESSAGE, MAX_REQUEST_NAME, SpaceRequest, is_old_invite, parse_access, request_link,
};
use spaces_core::space::{MAX_NAME, create_space_with, new_space_id};
use spaces_core::Error;
use wasm_bindgen::JsCast;

use super::gate::Starter;
use super::invitations::own_waiting_cards;
use super::switcher::space_name;
use super::workspace::fold;
use crate::account::{
    add_space, create as create_account, recover_with, sign_in_by_name, sign_in_with,
    signed_in_user, token_owner,
};
use crate::browser::{app_url, can_share, copy_to_clipboard, now_iso, share, window};
use crate::config::app;
use crate::device::{load_access, load_own_access, store_grant, store_key, suggested_username};
use crate::editor::Doc;
use crate::invites::own_member;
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
            <p class="muted">"In deinem Konto, auf allen deinen Geräten. Oben in der App wechselst du zwischen ihnen."</p>
            <ul class="space-list">{rows}</ul>
        </section>
    })
}

fn capitalize(text: &str) -> String {
    let mut chars = text.chars();
    chars.next().map(|c| c.to_uppercase().chain(chars).collect()).unwrap_or_default()
}

/// Creates a space: its name and the app's start option. Its key is random
/// and lives in the account; sharing it is an invitation with the key.
fn create_card<D: Doc>(spaces: Spaces, starter: Starter<D>, on_open: Callback<String>) -> impl IntoView {
    let name = RwSignal::new(String::new());
    let option = RwSignal::new(true);
    let busy = RwSignal::new(false);
    let error = RwSignal::new(None::<String>);
    let ready = move || !name.with(|n| n.trim().is_empty());
    let words = app().words;

    let submit = move |ev: leptos::ev::SubmitEvent| {
        ev.prevent_default();
        if !ready() {
            return;
        }
        let Some(token) = load_access() else { return };
        busy.set(true);
        error.set(None);
        let label = name.get_untracked().trim().to_owned();
        let document = (starter.document)(starter.option.is_some() && option.get_untracked());
        spawn_local(async move {
            let store = open_data_store(&token);
            let result = async {
                let kdf = random_key_params(&WebCrypto);
                let (raw, key) = new_random_key(&WebCrypto).await?;
                let members: Vec<_> = own_member().await.into_iter().collect();
                // A new id is free, unless chance strikes: then another one.
                for _ in 0..3 {
                    let space = spaces_core::Space { id: new_space_id(&WebCrypto), key: key.clone() };
                    let created = create_space_with(
                        &*store, &WebCrypto, &space, &kdf, &label, document.clone(), members.clone(), &now_iso(),
                    )
                    .await;
                    match created {
                        Ok(_) => {
                            store_key(&space.id, &kdf.salt, &key).await;
                            add_space(&space.id, &raw, &kdf.salt, &label).await?;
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
                "Für dich allein oder zum Teilen: Andere lädst du danach unter «Mehr» ein. Die App verschlüsselt "
                {words.content} " auf deinem Gerät mit einem eigenen Schlüssel, der in deinem Konto liegt – "
                "niemand sonst kann die Daten lesen, auch nicht der Admin."
            </p>
            <label class="field">
                <span class="field__label">"Name"</span>
                <input maxlength=MAX_NAME.to_string() placeholder=format!("z. B. {}", words.example)
                    prop:value=move || name.get() on:input=move |ev| name.set(event_target_value(&ev)) />
                <span class="field__hint">"Der Name ist nicht verschlüsselt: Der Admin und alle mit einem Zugangslink können ihn sehen, den Inhalt nicht."</span>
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

/// Without an account: create it with the person's access link, or sign in.
fn account_card(spaces: Spaces) -> impl IntoView {
    account_form(Callback::new(move |user| spaces.signed_in(user)))
}

/// Creating the account or signing in, also with the recovery key, for the
/// person whose access link this device has. `on_signed_in` gets the username.
#[component]
pub fn AccountForm(#[prop(into)] on_signed_in: Callback<String>) -> impl IntoView {
    account_form(on_signed_in)
}

fn account_form(on_signed_in: Callback<String>) -> impl IntoView {
    #[derive(Clone, Copy, PartialEq, Eq)]
    enum Mode {
        Checking,
        Create,
        SignIn,
        /// Forgot the password: the recovery key sets a new one.
        Recover,
    }
    let mode = RwSignal::new(Mode::Checking);
    // The account this device's token belongs to, if it has one.
    let owner = RwSignal::new(None::<String>);
    let username = RwSignal::new(suggested_username().to_lowercase());
    let password = RwSignal::new(String::new());
    let repeat = RwSignal::new(String::new());
    let recovery_key = RwSignal::new(String::new());
    let busy = RwSignal::new(false);
    let error = RwSignal::new(None::<String>);
    spawn_local(async move {
        match token_owner().await {
            Ok(Some(name)) => {
                username.try_set(name.clone());
                owner.try_set(Some(name));
                mode.try_set(Mode::SignIn);
            }
            Ok(None) => {
                mode.try_set(Mode::Create);
            }
            Err(e) => {
                error.try_set(Some(e.to_string()));
                mode.try_set(Mode::Create);
            }
        }
    });
    // What is wrong with a new password; None once it is hard enough to guess.
    let problem = move || password.with(|p| new_password_problem(p, &username.get()));
    let too_short = move || problem().is_some();
    let mismatch = move || repeat.with(|r| !r.is_empty() && *r != password.get());
    let ready = move || match mode.get() {
        Mode::Checking => false,
        Mode::Create => !username.with(|u| u.trim().is_empty()) && !too_short() && password.get() == repeat.get(),
        Mode::SignIn => !username.with(|u| u.trim().is_empty()) && !password.with(String::is_empty),
        Mode::Recover => {
            !username.with(|u| u.trim().is_empty())
                && !recovery_key.with(|k| k.trim().is_empty())
                && !too_short()
                && password.get() == repeat.get()
        }
    };
    let creating = move || mode.get() == Mode::Create;
    let recovering = move || mode.get() == Mode::Recover;
    // A new password is chosen when creating the account and when recovering it.
    let new_password = move || matches!(mode.get(), Mode::Create | Mode::Recover);
    let submit = move |ev: leptos::ev::SubmitEvent| {
        ev.prevent_default();
        if !ready() || busy.get_untracked() {
            return;
        }
        busy.set(true);
        error.set(None);
        let (name, secret, current) = (username.get_untracked(), password.get_untracked(), mode.get_untracked());
        let code = recovery_key.get_untracked();
        spawn_local(async move {
            let result = match current {
                Mode::Create => create_account(&name, &secret).await,
                Mode::Recover => recover_with(&name, &code, &secret).await,
                _ => sign_in_with(&name, &secret).await,
            };
            busy.try_set(false);
            match result {
                Ok(user) => on_signed_in.run(user),
                Err(e) => {
                    error.try_set(Some(e.to_string()));
                }
            }
        });
    };
    let switch = move |_| {
        error.set(None);
        mode.update(|m| *m = if *m == Mode::SignIn { Mode::Create } else { Mode::SignIn });
    };
    let forgot = move |_| {
        error.set(None);
        password.set(String::new());
        mode.update(|m| *m = if *m == Mode::Recover { Mode::SignIn } else { Mode::Recover });
    };
    let intro = move || match mode.get() {
        Mode::Checking => "Lade …".to_owned(),
        Mode::Create => "Einmal Benutzername und Passwort wählen. Dein Konto merkt sich die Schlüssel all deiner \
            Bereiche, in allen Apps: Auf einem neuen Gerät meldest du dich nur noch mit Benutzername und Passwort \
            an, ohne Link. Niemand sonst kann das Konto lesen, auch der Admin nicht."
            .to_owned(),
        Mode::Recover => "Passwort vergessen? Mit deinem Wiederherstellungsschlüssel setzt du ein neues. Du findest \
            ihn dort, wo du ihn aufgeschrieben hast (angezeigt wird er auf der Startseite unter «Einstellungen»)."
            .to_owned(),
        Mode::SignIn => match owner.get() {
            Some(name) => format!("Dein Zugang gehört zum Konto «{name}». Gib dein Passwort ein."),
            None => "Mit Benutzername und Passwort deines Kontos. Dieser Zugang wird dann Teil davon, \
                z. B. ein neuer Link, weil der alte abgelaufen ist."
                .to_owned(),
        },
    };
    let checking = move || mode.get() == Mode::Checking;
    view! {
        <form class="card start-card setup" on:submit=submit>
            <h2>{move || match mode.get() {
                Mode::Create => "Konto anlegen",
                Mode::Recover => "Neues Passwort setzen",
                _ => "Anmelden",
            }}</h2>
            <p class="muted">{intro}</p>
            <label class="field" hidden=move || checking() || (owner.with(Option::is_some) && !recovering())>
                <span class="field__label">"Benutzername"</span>
                <input autocomplete="username" autocapitalize="none" spellcheck="false"
                    maxlength=MAX_USERNAME.to_string() placeholder="z. B. anna"
                    prop:value=move || username.get() on:input=move |ev| username.set(event_target_value(&ev)) />
                <Show when=creating>
                    <span class="field__hint">
                        "Kleinbuchstaben, Ziffern, Punkt oder Bindestrich. Steht im Verlauf bei deinen Änderungen."
                    </span>
                </Show>
            </label>
            <Show when=recovering>
                <label class="field">
                    <span class="field__label">"Wiederherstellungsschlüssel"</span>
                    <input autocomplete="off" autocapitalize="characters" spellcheck="false" placeholder="XXXX-XXXX-…"
                        prop:value=move || recovery_key.get() on:input=move |ev| recovery_key.set(event_target_value(&ev)) />
                </label>
            </Show>
            <label class="field" hidden=checking
                class:field--invalid=move || new_password() && !password.with(String::is_empty) && too_short()>
                <span class="field__label">{move || if recovering() { "Neues Passwort" } else { "Passwort" }}</span>
                <input type="password" autocomplete=move || if new_password() { "new-password" } else { "current-password" }
                    prop:value=move || password.get() on:input=move |ev| password.set(event_target_value(&ev)) />
                <Show when=new_password>
                    {move || match problem() {
                        Some(p) if !password.with(String::is_empty) => view! { <span class="field__error">{p}</span> }.into_any(),
                        _ => view! { <span class="field__hint">{password_hint()}</span> }.into_any(),
                    }}
                </Show>
            </label>
            <Show when=new_password>
                <label class="field" class:field--invalid=mismatch>
                    <span class="field__label">"Passwort wiederholen"</span>
                    <input type="password" autocomplete="new-password"
                        prop:value=move || repeat.get() on:input=move |ev| repeat.set(event_target_value(&ev)) />
                    <Show when=mismatch><span class="field__error">"Stimmt nicht überein"</span></Show>
                </label>
            </Show>
            <Show when=creating>
                <p class="muted">
                    "Für den Fall, dass du das Passwort vergisst, bekommt dein Konto einen Wiederherstellungsschlüssel: "
                    "Auf der Startseite unter «Einstellungen» kannst du ihn anzeigen und aufschreiben. Ohne Passwort und "
                    "ohne ihn kommt niemand mehr an deine Bereiche."
                </p>
            </Show>
            <button type="submit" class="button button--primary" hidden=checking disabled=move || busy.get() || !ready()>
                {move || if busy.get() {
                    "Einen Moment …"
                } else {
                    match mode.get() {
                        Mode::Create => "Konto anlegen",
                        Mode::Recover => "Passwort setzen und anmelden",
                        _ => "Anmelden",
                    }
                }}
            </button>
            <Show when=move || matches!(mode.get(), Mode::SignIn | Mode::Recover)>
                <button type="button" class="link-button" on:click=forgot>
                    {move || if recovering() { "Zurück zur Anmeldung" } else { "Passwort vergessen?" }}
                </button>
            </Show>
            <Show when=move || !checking() && !recovering() && owner.with(Option::is_none)>
                <button type="button" class="link-button" on:click=switch>
                    {move || if creating() { "Ich habe schon ein Konto" } else { "Ich habe noch kein Konto" }}
                </button>
            </Show>
            {move || error.get().map(|e| view! { <p class="banner banner--error" role="alert">{e}</p> })}
        </form>
    }
}

/// Under a field for a new password.
pub fn password_hint() -> &'static str {
    "Am besten lässt du deinen Passwortmanager (z. B. den des Browsers oder des Handys) ein Passwort erzeugen und \
     speichern. Sonst: mindestens 16 Zeichen, z. B. vier zufällige Wörter. Weil man sich damit auf jedem Gerät \
     anmeldet, prüft die App, dass es schwer zu erraten ist."
}

/// Signing in on a browser without access link, with username and password
/// alone. `on_signed_in` gets the username.
#[component]
pub fn NameSignIn(#[prop(into)] on_signed_in: Callback<String>) -> impl IntoView {
    let username = RwSignal::new(String::new());
    let password = RwSignal::new(String::new());
    let busy = RwSignal::new(false);
    let error = RwSignal::new(None::<String>);
    let ready = move || !username.with(|u| u.trim().is_empty()) && !password.with(String::is_empty);
    let submit = move |ev: leptos::ev::SubmitEvent| {
        ev.prevent_default();
        if !ready() || busy.get_untracked() {
            return;
        }
        busy.set(true);
        error.set(None);
        let (name, secret) = (username.get_untracked(), password.get_untracked());
        spawn_local(async move {
            let result = sign_in_by_name(&name, &secret).await;
            busy.try_set(false);
            match result {
                Ok(user) => on_signed_in.run(user),
                Err(e) => {
                    error.try_set(Some(e.to_string()));
                }
            }
        });
    };
    view! {
        <form class="card start-card setup" on:submit=submit>
            <h2>"Anmelden"</h2>
            <p class="muted">"Mit Benutzername und Passwort deines Kontos, für alle Apps."</p>
            <label class="field">
                <span class="field__label">"Benutzername"</span>
                <input autocomplete="username" autocapitalize="none" spellcheck="false"
                    maxlength=MAX_USERNAME.to_string() placeholder="z. B. anna"
                    prop:value=move || username.get() on:input=move |ev| username.set(event_target_value(&ev)) />
            </label>
            <label class="field">
                <span class="field__label">"Passwort"</span>
                <input type="password" autocomplete="current-password"
                    prop:value=move || password.get() on:input=move |ev| password.set(event_target_value(&ev)) />
            </label>
            <button type="submit" class="button button--primary" disabled=move || busy.get() || !ready()>
                {move || if busy.get() { "Einen Moment …" } else { "Anmelden" }}
            </button>
            <p class="muted">
                "Noch kein Konto? Öffne den persönlichen Zugangslink, den du vom Admin bekommen hast. Hast du die App "
                "auf dem Home-Bildschirm, lege das Konto im Browser an und melde dich ein paar Minuten später hier an. "
                "Passwort vergessen? Öffne deinen Zugangslink, dort geht es mit dem Wiederherstellungsschlüssel."
            </p>
            {move || error.get().map(|e| view! { <p class="banner banner--error" role="alert">{e}</p> })}
        </form>
    }
}

/// Set by the hub in this tab: the pages send no referrer, so this is how an
/// app knows that going back leads to the hub and not off the site.
const FROM_HUB: &str = "spaces.fromHub";

/// For the hub: marks this tab as having shown it.
pub fn mark_hub_shown() {
    if let Ok(Some(storage)) = window().session_storage() {
        let _ = storage.set_item(FROM_HUB, "1");
    }
}

/// «← Alle Apps» in the header of the start page: goes back like the browser's
/// own back button when the app was opened from the hub in this tab, so the
/// hub keeps its scroll position. Opened directly (Home Screen, bookmark, a
/// new tab), there is nothing of ours to go back to, so it opens the hub.
#[component]
pub fn BackToApps() -> impl IntoView {
    let back = move |_| {
        let window = window();
        let from_hub = window
            .session_storage()
            .ok()
            .flatten()
            .is_some_and(|s| s.get_item(FROM_HUB).ok().flatten().is_some());
        let went_back =
            from_hub && window.history().is_ok_and(|h| h.length().unwrap_or(0) > 1 && h.back().is_ok());
        if !went_back {
            let _ = window.location().assign("/");
        }
    };
    view! { <button type="button" class="button button--ghost" on:click=back>"← Alle Apps"</button> }
}

/// For the right of an app's header: who is signed in, and the gear that
/// opens the account's settings in the hub (also where to sign out).
#[component]
pub fn AccountCorner() -> impl IntoView {
    let user = use_context::<Spaces>().map(|s| s.user).unwrap_or_else(|| RwSignal::new(signed_in_user()));
    move || {
        user.get().map(|user| {
            view! {
                <div class="account-corner">
                    <span class="account-corner__user muted">"Angemeldet als " <strong>{user}</strong></span>
                    <a class="account-corner__settings" href="/#einstellungen" aria-label="Einstellungen" title="Einstellungen">
                        {gear_icon()}
                    </a>
                </div>
            }
        })
    }
}

/// A gear (settings), drawn in the text colour.
pub fn gear_icon() -> impl IntoView {
    view! {
        <svg viewBox="0 0 24 24" width="22" height="22" aria-hidden="true" fill="none"
            stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round">
            <circle cx="12" cy="12" r="3" />
            <path d="M19.4 15a1.65 1.65 0 0 0 .33 1.82l.06.06a2 2 0 1 1-2.83 2.83l-.06-.06a1.65 1.65 0 0 0-1.82-.33 1.65 1.65 0 0 0-1 1.51V21a2 2 0 1 1-4 0v-.09A1.65 1.65 0 0 0 9 19.4a1.65 1.65 0 0 0-1.82.33l-.06.06a2 2 0 1 1-2.83-2.83l.06-.06A1.65 1.65 0 0 0 4.68 15a1.65 1.65 0 0 0-1.51-1H3a2 2 0 1 1 0-4h.09A1.65 1.65 0 0 0 4.6 9a1.65 1.65 0 0 0-.33-1.82l-.06-.06a2 2 0 1 1 2.83-2.83l.06.06A1.65 1.65 0 0 0 9 4.68a1.65 1.65 0 0 0 1-1.51V3a2 2 0 1 1 4 0v.09a1.65 1.65 0 0 0 1 1.51 1.65 1.65 0 0 0 1.82-.33l.06-.06a2 2 0 1 1 2.83 2.83l-.06.06A1.65 1.65 0 0 0 19.4 9a1.65 1.65 0 0 0 1.51 1H21a2 2 0 1 1 0 4h-.09a1.65 1.65 0 0 0-1.51 1z" />
        </svg>
    }
}

/// For a new access link when the old one expired, e.g. in the app on the home
/// screen, which a tapped link does not reach on the iPhone. Without access
/// there is no such card: an access link is opened, and signing in needs only
/// username and password.
fn paste_card(spaces: Spaces, on_access: Callback<()>) -> impl IntoView {
    let text = RwSignal::new(String::new());
    let error = RwSignal::new(None::<String>);
    let done = RwSignal::new(false);
    let submit = move |ev: leptos::ev::SubmitEvent| {
        ev.prevent_default();
        let pasted = text.get_untracked();
        if is_old_invite(&pasted) {
            text.set(String::new());
            spaces.old_link.set(true);
        } else if let Some(grant) = parse_access(&pasted) {
            store_grant(&grant);
            text.set(String::new());
            done.set(true);
            on_access.run(());
        } else {
            error.set(Some("Das ist kein gültiger Link.".into()));
        }
    };
    let user = signed_in_user();
    view! {
        <section class="card start-card stack">
            <h2>"Eingeladen werden"</h2>
            <p class="muted">
                "Sag der Person deinen Benutzernamen" {user.map(|user| view! { ": " <strong>{user}</strong> })}
                ". Lädt sie dich ein, erscheint die Einladung hier und auf der Startseite aller Apps."
            </p>
            {fold("Neuen Zugangslink einfügen", "wenn der alte abgelaufen ist".to_owned(), view! {
                <form class="stack" on:submit=submit>
                    <label class="field">
                        <span class="field__label">"Zugangslink vom Admin"</span>
                        <textarea rows="3" spellcheck="false" prop:value=move || text.get()
                            on:input=move |ev| { text.set(event_target_value(&ev)); error.set(None); done.set(false); }></textarea>
                    </label>
                    <div>
                        <button type="submit" class="button" disabled=move || text.with(|t| t.trim().is_empty())>"Übernehmen"</button>
                    </div>
                    {move || done.get().then(|| view! { <p class="banner" role="status">"Dein neuer Zugang ist gespeichert."</p> })}
                    {move || error.get().map(|e| view! { <p class="banner banner--error" role="alert">{e}</p> })}
                </form>
            })}
        </section>
    }
}

/// After opening an invitation link of earlier versions.
fn old_link_note(spaces: Spaces) -> impl IntoView {
    move || {
        spaces.old_link.get().then(|| view! {
            <section class="card start-card stack">
                <h2>"Dieser Einladungslink gilt nicht mehr"</h2>
                <p class="muted">
                    "Eingeladen wird jetzt mit dem Benutzernamen: Bitte die Person, dich unter «Mehr» noch einmal einzuladen. "
                    "Die Einladung erscheint dann hier. Warst du schon dabei, bleibt alles, wie es ist."
                </p>
                <div>
                    <button type="button" class="button button--ghost" on:click=move |_| spaces.old_link.set(false)>"Verstanden"</button>
                </div>
            </section>
        })
    }
}

/// Without access: a request the admin answers with an access link. `subject`
/// is what the access is for, e.g. the app's name; the link opens this page's app.
#[component]
pub fn RequestCard(subject: &'static str) -> impl IntoView {
    let name = RwSignal::new(String::new());
    let message = RwSignal::new(String::new());
    let link = RwSignal::new(None::<String>);
    let copied = RwSignal::new(false);
    let submit = move |ev: leptos::ev::SubmitEvent| {
        ev.prevent_default();
        let request = SpaceRequest { name: name.get_untracked(), message: message.get_untracked() };
        let url = request_link(&request, &app_url());
        link.set(Some(url.clone()));
        copied.set(false);
        let text = format!("Zugang für {subject}: {}", request.name.trim());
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
    // Only the person's own access link leads to an account.
    let has_access = RwSignal::new(load_own_access().is_some());
    let on_access = Callback::new(move |()| has_access.set(true));
    if spaces.user.get_untracked().is_none() && signed_in_user().is_some() {
        spaces.user.set(signed_in_user());
    }
    move || match (has_access.get(), spaces.user.get()) {
        (true, Some(_)) => view! {
            // Two stacks, not four grid cells: the cards differ a lot in
            // height, and in a grid row the short ones leave holes.
            <div class="start-stack">
                {old_link_note(spaces)}
                {own_waiting_cards(spaces, false, on_open)}
                <super::settings::LoginReminder />
                {move || spaces_card(spaces.list.with(|l| l.spaces.clone()), on_open)}
                {create_card(spaces, starter, on_open)}
            </div>
            <div class="start-stack">
                {paste_card(spaces, on_access)}
            </div>
        }
        .into_any(),
        (true, None) => view! {
            {old_link_note(spaces)}
            {account_card(spaces)}
        }
        .into_any(),
        (false, _) => view! {
            {old_link_note(spaces)}
            <NameSignIn on_signed_in=move |user: String| {
                has_access.set(true);
                spaces.signed_in(user);
            } />
            <RequestCard subject=app().title />
        }
        .into_any(),
    }
}
