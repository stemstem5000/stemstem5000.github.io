//! The online part of an app's start page: the account's spaces,
//! creating a new one, the invitations that wait. And the forms with which the
//! hub signs people in, creates accounts and sends requests for access.

use leptos::prelude::*;
use leptos::task::spawn_local;
use spaces_core::Error;
use spaces_core::account::{MAX_USERNAME, new_password_problem};
use spaces_core::crypto::{new_random_key, random_key_params};
use spaces_core::device::KnownSpace;
use spaces_core::lang::tr;
use spaces_core::links::{DeviceAccess, MAX_REQUEST_MESSAGE, MAX_REQUEST_NAME, SpaceRequest, request_link};
use spaces_core::space::{MAX_NAME, copy_name, create_space_with, new_space_id};
use spaces_core::trf;
use wasm_bindgen::JsCast;

use super::gate::{Starter, read_document};
use super::invitations::own_waiting_cards;
use super::settings::recovery_key_view;
use super::switcher::space_name;
use crate::account::{
    Recovery, add_space, check_recovery, create_with_passkey, recover_by_passkey, recover_with, sign_in_by_name,
    sign_in_by_passkey, sign_in_with, signed_in_user, token_owner, usernames, ways_of,
};
use crate::browser::{can_share, copy_to_clipboard, hub_url, now_iso, share};
use crate::config::app;
use crate::device::{load_access, load_own_access, store_key, suggested_username};
use crate::editor::Doc;
use crate::invites::own_member;
use crate::mode::SETTINGS_HASH;
use crate::passkey;
use crate::pictures::own_avatar;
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
    let words = app().words();
    Some(view! {
        <section class="card start-card start-card--resume">
            <h2>{tr("Deine ", "Your ")} {words.spaces}</h2>
            <p class="muted">{tr("In deinem Konto, auf allen deinen Geräten. Oben in der App wechselst du zwischen ihnen.", "In your account, on all your devices. You switch between them at the top of the app.")}</p>
            <ul class="space-list">{rows}</ul>
        </section>
    })
}

pub(super) fn capitalize(text: &str) -> String {
    let mut chars = text.chars();
    chars.next().map(|c| c.to_uppercase().chain(chars).collect()).unwrap_or_default()
}

/// Creates a space with this content, for this person alone, and returns its id.
/// Its key is random and lives in the account; sharing it is an invitation with the key.
async fn make_space<D: Doc>(token: &str, label: &str, document: D) -> Result<String, Error> {
    let store = open_data_store(token);
    let kdf = random_key_params(&WebCrypto);
    let (raw, key) = new_random_key(&WebCrypto).await?;
    let members: Vec<_> = own_member().await.into_iter().collect();
    // A new id is free, unless chance strikes: then another one.
    for _ in 0..3 {
        let space = spaces_core::Space { id: new_space_id(&WebCrypto), key: key.clone() };
        let created =
            create_space_with(&*store, &WebCrypto, &space, &kdf, label, document.clone(), members.clone(), &now_iso())
                .await;
        match created {
            Ok(_) => {
                store_key(&space.id, &kdf.salt, &key).await;
                add_space(&space.id, &raw, &kdf.salt, label).await?;
                return Ok(space.id);
            }
            Err(Error::Conflict) => continue,
            Err(e) => return Err(e),
        }
    }
    Err(Error::Conflict)
}

/// A form for a new space on its way: what [`create_card`] and [`copy_card`] share.
#[derive(Clone, Copy)]
struct NewSpace {
    spaces: Spaces,
    on_open: Callback<String>,
    name: RwSignal<String>,
    /// The person changed the name: no more suggestions.
    typed: RwSignal<bool>,
    busy: RwSignal<bool>,
    error: RwSignal<Option<String>>,
}

impl NewSpace {
    fn new(spaces: Spaces, on_open: Callback<String>) -> Self {
        Self {
            spaces,
            on_open,
            name: RwSignal::new(String::new()),
            typed: RwSignal::new(false),
            busy: RwSignal::new(false),
            error: RwSignal::new(None),
        }
    }

    fn ready(self) -> bool {
        !self.busy.get() && !self.name.with(|n| n.trim().is_empty())
    }

    fn suggest(self, name: String) {
        if !self.typed.get_untracked() {
            self.name.set(name);
        }
    }

    /// Creates the space with this content and opens it.
    fn submit<D: Doc>(self, content: impl Future<Output = Result<D, Error>> + 'static) {
        if !untrack(|| self.ready()) {
            return;
        }
        let Some(token) = load_access() else { return };
        self.busy.set(true);
        self.error.set(None);
        let label = self.name.get_untracked().trim().to_owned();
        spawn_local(async move {
            let result = async { make_space(&token, &label, content.await?).await }.await;
            self.busy.try_set(false);
            match result {
                Ok(id) => {
                    self.spaces.add_created(&DeviceAccess { space_id: id.clone(), token }, &label);
                    self.on_open.run(id);
                }
                Err(Error::Access) => {
                    self.error.try_set(Some(
                        tr(
                            "Der Zugang gilt nicht (mehr). Bitte um einen neuen Zugangslink.",
                            "The access is not valid (any more). Ask for a new access link.",
                        )
                        .into(),
                    ));
                }
                Err(e) => {
                    self.error.try_set(Some(e.to_string()));
                }
            }
        });
    }

    fn name_field(self) -> impl IntoView {
        view! {
            <label class="field">
                <span class="field__label">{tr("Name", "Name")}</span>
                <input maxlength=MAX_NAME.to_string() placeholder=trf!("z. B. {}", "e.g. {}", app().words().example)
                    prop:value=move || self.name.get()
                    on:input=move |ev| { self.typed.set(true); self.name.set(event_target_value(&ev)); } />
                <span class="field__hint">{tr("Name und Inhalt sind verschlüsselt: Nur du und die Leute, mit denen du teilst, sehen sie.", "Name and content are encrypted: only you and the people you share with see them.")}</span>
            </label>
        }
    }

    fn button(self, label: &'static str, busy: &'static str) -> impl IntoView {
        view! {
            <button type="submit" class="button button--primary" disabled=move || !self.ready()>
                {move || if self.busy.get() { busy } else { label }}
            </button>
            {move || self.error.get().map(|e| view! { <p class="banner banner--error" role="alert">{e}</p> })}
        }
    }
}

/// The names of the person's spaces, to suggest one that is free.
fn taken_names(spaces: Spaces) -> Vec<String> {
    spaces.list.with(|l| l.spaces.iter().map(|s| s.label.trim().to_owned()).collect())
}

/// Creates an empty space: its name and the app's start option.
fn create_card<D: Doc>(spaces: Spaces, starter: Starter<D>, on_open: Callback<String>) -> impl IntoView {
    let new = NewSpace::new(spaces, on_open);
    let option = RwSignal::new(true);
    let words = app().words();
    // The list may arrive later: a name that is taken is not suggested.
    Effect::new(move |_| {
        let user = spaces.user.get().unwrap_or_default();
        let today: String = now_iso().chars().take(10).collect();
        let suggestion = starter.suggest.map(|f| f(&user, &today)).unwrap_or_default();
        new.suggest(if taken_names(spaces).contains(&suggestion) { String::new() } else { suggestion });
    });
    let submit = move |ev: leptos::ev::SubmitEvent| {
        ev.prevent_default();
        let fresh = (starter.document)(starter.option.is_some() && option.get_untracked());
        new.submit(async move { Ok(fresh) });
    };
    view! {
        <form class="card start-card setup" on:submit=submit>
            <h2>{tr(format!("{} anlegen", capitalize(words.a_new_space)), format!("Create {}", words.a_new_space))}</h2>
            <p class="muted">
                {tr("Für dich allein oder zum Teilen: Andere lädst du danach in den Einstellungen ein. Die App verschlüsselt ", "Just for you or for sharing: you can invite others in the settings afterwards. The app encrypts ")}
                {words.content} {tr(" auf deinem Gerät mit einem eigenen Schlüssel, der in deinem Konto liegt – ", " on your device with its own key, which is in your account – ")}
                {tr("niemand sonst kann die Daten lesen, auch nicht der Admin.", "nobody else can read the data, not even the admin.")}
            </p>
            {new.name_field()}
            {starter.option.map(|label| view! {
                <label class="checkbox">
                    <input type="checkbox" prop:checked=move || option.get() on:change=move |ev| option.set(event_target_checked(&ev)) />
                    {label}
                </label>
            })}
            {new.button(tr("Anlegen", "Create"), tr("Lege an …", "Creating …"))}
        </form>
    }
}

/// Copies one of the person's spaces: only its content, not its people or
/// history. Shown where the app offers it and there is something to copy.
fn copy_card<D: Doc>(spaces: Spaces, starter: Starter<D>, on_open: Callback<String>) -> impl IntoView {
    let shown = Memo::new(move |_| starter.copy && spaces.list.with(|l| !l.spaces.is_empty()));
    move || shown.get().then(|| copy_form::<D>(spaces, on_open))
}

fn copy_form<D: Doc>(spaces: Spaces, on_open: Callback<String>) -> impl IntoView {
    let new = NewSpace::new(spaces, on_open);
    // The id of the chosen space; the first one until then.
    let chosen = RwSignal::new(None::<String>);
    let source = move || {
        spaces.list.with(|l| {
            chosen.with(|id| l.spaces.iter().find(|s| Some(&s.id) == id.as_ref())).or(l.spaces.first()).cloned()
        })
    };
    Effect::new(move |_| {
        if let Some(known) = source() {
            new.suggest(copy_name(&space_name(&known.label, &known.id), &taken_names(spaces)));
        }
    });
    let submit = move |ev: leptos::ev::SubmitEvent| {
        ev.prevent_default();
        if let Some(known) = untrack(source) {
            new.submit(async move { read_document::<D>(&known).await });
        }
    };
    let options = move || {
        let selected = source().map(|s| s.id);
        spaces.list.with(|l| {
            l.spaces
                .iter()
                .map(|s| view! {
                    <option value=s.id.clone() selected=selected.as_ref() == Some(&s.id)>{space_name(&s.label, &s.id)}</option>
                })
                .collect_view()
        })
    };
    view! {
        <form class="card start-card setup" on:submit=submit>
            <h2>{capitalize(app().words().space)} {tr(" kopieren", ": copy")}</h2>
            <p class="muted">
                {tr("Die Kopie gehört nur dir. Wer beim Original dabei ist und frühere Versionen kommen nicht mit.", "The copy belongs only to you. The members of the original and earlier versions are not copied.")}
            </p>
            <label class="field">
                <span class="field__label">{tr("Original", "Original")}</span>
                <select on:change=move |ev| chosen.set(Some(event_target_value(&ev)))>{options}</select>
            </label>
            {new.name_field()}
            {new.button(tr("Kopieren", "Copy"), tr("Kopiere …", "Copying …"))}
        </form>
    }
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
        /// No way in anymore: the recovery key leads to a new passkey.
        Recover,
    }
    let mode = RwSignal::new(Mode::Checking);
    // The account this device's token belongs to, if it has one.
    let owner = RwSignal::new(None::<String>);
    let username = RwSignal::new(suggested_username().to_lowercase());
    let password = RwSignal::new(String::new());
    let repeat = RwSignal::new(String::new());
    let recovery_key = RwSignal::new(String::new());
    // Recovering an older account that has a password sets a new one, where a passkey is not possible or wanted.
    let by_password = RwSignal::new(!passkey::supported());
    // Signing in asks for a passkey; the fields for the password only show once that failed or was not wanted.
    let typed = RwSignal::new(!passkey::supported());
    // What the account of this device's token has: a password, passkeys.
    let has = RwSignal::new((true, true));
    // The recovery key was right: the next tap makes the passkey.
    let proven = RwSignal::new(None::<Recovery>);
    let taken = RwSignal::new(Vec::<String>::new());
    // Just made with a passkey: username and recovery key, to write down before going on.
    let made = RwSignal::new(None::<(String, String)>);
    let busy = RwSignal::new(false);
    let error = RwSignal::new(None::<String>);
    spawn_local(async move {
        match token_owner().await {
            Ok(Some(name)) => {
                if let Ok((password, passkeys)) = ways_of(&name).await {
                    has.try_set((password, passkeys));
                    typed.try_update(|t| *t = password && (*t || !passkeys));
                }
                username.try_set(name.clone());
                owner.try_set(Some(name));
                mode.try_set(Mode::SignIn);
            }
            Ok(None) => {
                mode.try_set(Mode::Create);
                // Known before the browser makes a passkey for a name that is taken.
                if let Ok(names) = usernames().await {
                    taken.try_set(names);
                }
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
    let is_taken = move || {
        let name = username.with(|u| u.trim().to_lowercase());
        mode.get() == Mode::Create && taken.with(|t| t.contains(&name))
    };
    let ready = move || match mode.get() {
        Mode::Checking => false,
        Mode::Create => passkey::supported() && !username.with(|u| u.trim().is_empty()) && !is_taken(),
        Mode::SignIn => !typed.get() || (!username.with(|u| u.trim().is_empty()) && !password.with(String::is_empty)),
        Mode::Recover => {
            !username.with(|u| u.trim().is_empty())
                && !recovery_key.with(|k| k.trim().is_empty())
                && (!by_password.get() || (!too_short() && password.get() == repeat.get()))
        }
    };
    let creating = move || mode.get() == Mode::Create;
    let recovering = move || mode.get() == Mode::Recover;
    let new_password = move || recovering() && by_password.get();
    let sign_in_passkey = move || {
        if busy.get_untracked() {
            return;
        }
        busy.set(true);
        error.set(None);
        spawn_local(async move {
            let result = sign_in_by_passkey().await;
            busy.try_set(false);
            match result {
                Ok(user) => on_signed_in.run(user),
                Err(e) => {
                    error.try_set(Some(e.to_string()));
                    typed.try_set(has.get_untracked().0);
                }
            }
        });
    };
    let submit = move |ev: leptos::ev::SubmitEvent| {
        ev.prevent_default();
        if !ready() || busy.get_untracked() {
            return;
        }
        if mode.get_untracked() == Mode::SignIn && !typed.get_untracked() {
            sign_in_passkey();
            return;
        }
        busy.set(true);
        error.set(None);
        let (name, secret, current) = (username.get_untracked(), password.get_untracked(), mode.get_untracked());
        let code = recovery_key.get_untracked();
        let (with_password, ticket) = (by_password.get_untracked(), proven.get_untracked());
        spawn_local(async move {
            if current == Mode::Create {
                match create_with_passkey(&name).await {
                    Ok(account) => {
                        made.try_set(Some(account));
                    }
                    Err(e) => {
                        error.try_set(Some(e.to_string()));
                    }
                }
                busy.try_set(false);
                return;
            }
            let result = match (current, ticket) {
                (Mode::Recover, _) if with_password => recover_with(&name, &code, &secret).await,
                (Mode::Recover, Some(ticket)) => recover_by_passkey(&ticket).await,
                (Mode::Recover, None) => {
                    let checked = check_recovery(&name, &code).await;
                    busy.try_set(false);
                    match checked {
                        Ok(ticket) => {
                            proven.try_set(Some(ticket));
                        }
                        Err(e) => {
                            error.try_set(Some(e.to_string()));
                        }
                    }
                    return;
                }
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
        proven.set(None);
        mode.update(|m| *m = if *m == Mode::Recover { Mode::SignIn } else { Mode::Recover });
    };
    let intro = move || {
        match mode.get() {
        Mode::Checking => tr("Lade …", "Loading …").to_owned(),
        Mode::Create if !passkey::supported() => tr("Ein Konto braucht einen Passkey, und dieser Browser kann keine. Öffne den \
            Zugangslink in einem aktuellen Browser, z. B. Safari oder Chrome.", "An account needs a passkey, and this browser does not support them. Open the access link in a current browser, e.g. Safari or Chrome.")
            .to_owned(),
        Mode::Create => tr("Wähl einen Benutzernamen und leg einen Passkey an: Auf einem neuen Gerät \
            meldest du dich damit an, mit Face ID, Fingerabdruck oder PIN, ohne Passwort und ohne Link. Dein Konto merkt \
            sich die Schlüssel all deiner Bereiche. Niemand sonst kann es lesen, auch der Admin nicht.", "Choose a username and create a passkey: you use it to sign in on a new device, with Face ID, fingerprint or PIN, without a password and without a link. Your account remembers the keys of all your spaces. Nobody else can read it, not even the admin.")
            .to_owned(),
        Mode::Recover if by_password.get() => tr("Mit deinem Wiederherstellungsschlüssel setzt du ein neues Passwort. Das geht \
            nur bei Konten, die noch eines haben.", "Set a new password with your recovery key. This only works for accounts that still have one.")
            .to_owned(),
        Mode::Recover if proven.with(Option::is_some) => tr("Der Schlüssel stimmt. Leg jetzt einen neuen Passkey an; ein \
            Passwort hat dein Konto danach nicht mehr.", "The key is correct. Now create a new passkey; your account will no longer have a password afterwards.")
            .to_owned(),
        Mode::Recover => tr("Passwort vergessen oder Passkey verloren? Mit deinem Wiederherstellungsschlüssel legst du einen \
            neuen Passkey an. Du findest den Schlüssel dort, wo du ihn aufgeschrieben hast.", "Forgot your password or lost your passkey? With your recovery key you create a new passkey. You will find the key where you wrote it down.")
            .to_owned(),
        Mode::SignIn => match owner.get() {
            Some(name) => trf!("Dein Zugang gehört zum Konto «{name}». Melde dich damit an.", "Your access belongs to the account “{name}”. Sign in with it."),
            None => tr("Melde dich mit deinem Konto an. Dieser Zugang wird dann Teil davon, \
                z. B. ein neuer Link, weil der alte abgelaufen ist.", "Sign in with your account. This access then becomes part of it, e.g. a new link because the old one has expired.")
                .to_owned(),
        },
    }
    };
    let checking = move || mode.get() == Mode::Checking;
    let form = move || {
        view! {
            <form class="card start-card setup" on:submit=submit>
                <h2>{move || match mode.get() {
                    Mode::Create => tr("Konto anlegen", "Create account"),
                    Mode::Recover => tr("Konto wiederherstellen", "Restore account"),
                    _ => tr("Anmelden", "Sign in"),
                }}</h2>
                <p class="muted">{intro}</p>
                <label class="field" hidden=move || checking() || (mode.get() == Mode::SignIn && !typed.get()) || (owner.with(Option::is_some) && !recovering())>
                    <span class="field__label">{tr("Benutzername", "Username")}</span>
                    <input autocomplete="username" autocapitalize="none" spellcheck="false"
                        maxlength=MAX_USERNAME.to_string() placeholder=tr("z. B. anna", "e.g. anna")
                        prop:value=move || username.get() on:input=move |ev| { username.set(event_target_value(&ev)); proven.set(None); } />
                    <Show when=is_taken><span class="field__error">{tr("Diesen Benutzernamen gibt es schon.", "This username is already taken.")}</span></Show>
                    <Show when=creating>
                        <span class="field__hint">
                            {tr("Kleinbuchstaben, Ziffern, Punkt oder Bindestrich. Steht im Verlauf bei deinen Änderungen.", "Lower case letters, digits, dots or hyphens. Shown in the history next to your changes.")}
                        </span>
                    </Show>
                </label>
                <Show when=recovering>
                    <label class="field">
                        <span class="field__label">{tr("Wiederherstellungsschlüssel", "Recovery key")}</span>
                        <input autocomplete="off" autocapitalize="characters" spellcheck="false" placeholder="XXXX-XXXX-…"
                            prop:value=move || recovery_key.get() on:input=move |ev| { recovery_key.set(event_target_value(&ev)); proven.set(None); } />
                    </label>
                </Show>
                <label class="field" hidden=move || checking() || creating() || (mode.get() == Mode::SignIn && !typed.get()) || (recovering() && !by_password.get())
                    class:field--invalid=move || new_password() && !password.with(String::is_empty) && too_short()>
                    <span class="field__label">{move || if recovering() { tr("Neues Passwort", "New password") } else { tr("Passwort", "Password") }}</span>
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
                        <span class="field__label">{tr("Passwort wiederholen", "Repeat password")}</span>
                        <input type="password" autocomplete="new-password"
                            prop:value=move || repeat.get() on:input=move |ev| repeat.set(event_target_value(&ev)) />
                        <Show when=mismatch><span class="field__error">{tr("Stimmt nicht überein", "Does not match")}</span></Show>
                    </label>
                </Show>
                <Show when=creating>
                    <p class="muted">
                        {tr("Für den Fall, dass du nicht mehr hineinkommst, bekommt dein Konto einen Wiederherstellungsschlüssel: ", "In case you can no longer get in, your account gets a recovery key: ")}
                        {tr("Du siehst ihn gleich nach dem Anlegen. Ohne Passkey und ", "you see it right after creating the account. Without a passkey and ")}
                        {tr("ihn kommt niemand mehr an deine Bereiche.", "this key nobody can get to your spaces any more.")}
                    </p>
                </Show>
                <button type="submit" class="button button--primary" hidden=checking disabled=move || busy.get() || !ready()>
                    {move || if busy.get() {
                        tr("Einen Moment …", "One moment …")
                    } else {
                        match mode.get() {
                            Mode::Create => tr("Konto mit Passkey anlegen", "Create account with passkey"),
                            Mode::Recover if by_password.get() => tr("Passwort setzen und anmelden", "Set password and sign in"),
                            Mode::Recover if proven.with(Option::is_some) => tr("Neuen Passkey anlegen", "Create new passkey"),
                            Mode::Recover => tr("Weiter", "Continue"),
                            _ => tr("Anmelden", "Sign in"),
                        }
                    }}
                </button>
                <Show when=move || mode.get() == Mode::SignIn && !typed.get() && has.get().0>
                    <button type="button" class="link-button" on:click=move |_| { error.set(None); typed.set(true); }>
                        {tr("Mit Passwort anmelden", "Sign in with password")}
                    </button>
                </Show>
                <Show when=move || mode.get() == Mode::SignIn && typed.get() && has.get().1 && passkey::supported()>
                    <button type="button" class="button" on:click=move |_| sign_in_passkey() disabled=move || busy.get()>
                        {tr("Mit Passkey anmelden", "Sign in with passkey")}
                    </button>
                </Show>
                <Show when=move || recovering() && passkey::supported()>
                    <button type="button" class="link-button" on:click=move |_| { error.set(None); by_password.update(|p| *p = !*p); }>
                        {move || if by_password.get() { tr("Lieber einen Passkey anlegen", "Create a passkey instead") } else { tr("Lieber ein neues Passwort setzen", "Set a new password instead") }}
                    </button>
                </Show>
                <Show when=move || matches!(mode.get(), Mode::SignIn | Mode::Recover)>
                    <button type="button" class="link-button" on:click=forgot>
                        {move || if recovering() { tr("Zurück zur Anmeldung", "Back to signing in") } else { tr("Kommst du nicht hinein? Wiederherstellen", "Cannot get in? Restore") }}
                    </button>
                </Show>
                <Show when=move || !checking() && !recovering() && owner.with(Option::is_none)>
                    <button type="button" class="link-button" on:click=switch>
                        {move || if creating() { tr("Ich habe schon ein Konto", "I already have an account") } else { tr("Ich habe noch kein Konto", "I do not have an account yet") }}
                    </button>
                </Show>
                {move || error.get().map(|e| view! { <p class="banner banner--error" role="alert">{e}</p> })}
            </form>
        }
    };
    move || {
        match made.get() {
        None => form().into_any(),
        Some((user, key)) => view! {
            <section class="card start-card stack">
                <h2>{tr("Schreib diesen Schlüssel auf", "Write down this key")}</h2>
                <p class="muted">
                    {tr("Dein Konto ist angelegt. Verlierst du deinen Passkey, kommst du nur mit diesem ", "Your account has been created. If you lose your passkey, this recovery key is the ")}
                    {tr("Wiederherstellungsschlüssel wieder hinein. Schreib ihn am besten auf Papier und gib ihn niemandem. ", "only way back in. It is best to write it on paper and give it to nobody. ")}
                    {tr("Unter «Konto» kannst du ihn wieder anzeigen.", "You can show it again under “Account”.")}
                </p>
                {recovery_key_view(key)}
                <div>
                    <button type="button" class="button button--primary" on:click=move |_| on_signed_in.run(user.clone())>
                        {tr("Ich habe ihn aufgeschrieben", "I have written it down")}
                    </button>
                </div>
            </section>
        }
        .into_any(),
    }
    }
}

/// Under a field for a new password.
pub fn password_hint() -> &'static str {
    tr(
        "Am besten lässt du deinen Passwortmanager (z. B. den des Browsers oder des Handys) ein Passwort erzeugen und \
     speichern. Sonst: mindestens 16 Zeichen, z. B. vier zufällige Wörter. Weil man sich damit auf jedem Gerät \
     anmeldet, prüft die App, dass es schwer zu erraten ist.",
        "It is best to let your password manager (e.g. the one in your browser or phone) create and save a password. Otherwise: at least 16 characters, e.g. four random words. Because you use it to sign in on every device, the app checks that it is hard to guess.",
    )
}

/// Signing in on a browser without access link, with a passkey. The fields
/// for username and password only show once that failed or was not wanted. `on_signed_in` gets the username.
#[component]
pub fn NameSignIn(#[prop(into)] on_signed_in: Callback<String>) -> impl IntoView {
    let username = RwSignal::new(String::new());
    let password = RwSignal::new(String::new());
    let busy = RwSignal::new(false);
    let error = RwSignal::new(None::<String>);
    let typed = RwSignal::new(!passkey::supported());
    let ready = move || !typed.get() || (!username.with(|u| u.trim().is_empty()) && !password.with(String::is_empty));
    let with_passkey = move || {
        if busy.get_untracked() {
            return;
        }
        busy.set(true);
        error.set(None);
        spawn_local(async move {
            let result = sign_in_by_passkey().await;
            busy.try_set(false);
            match result {
                Ok(user) => on_signed_in.run(user),
                Err(e) => {
                    error.try_set(Some(e.to_string()));
                    typed.try_set(true);
                }
            }
        });
    };
    let submit = move |ev: leptos::ev::SubmitEvent| {
        ev.prevent_default();
        if !ready() || busy.get_untracked() {
            return;
        }
        if !typed.get_untracked() {
            with_passkey();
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
            <h2>{tr("Anmelden", "Sign in")}</h2>
            <p class="muted">{move || if typed.get() {
                tr("Mit Benutzername und Passwort deines Kontos, für alle Apps.", "With the username and password of your account, for all apps.")
            } else {
                tr("Mit deinem Passkey, für alle Apps.", "With your passkey, for all apps.")
            }}</p>
            <label class="field" hidden=move || !typed.get()>
                <span class="field__label">{tr("Benutzername", "Username")}</span>
                <input autocomplete="username" autocapitalize="none" spellcheck="false"
                    maxlength=MAX_USERNAME.to_string() placeholder=tr("z. B. anna", "e.g. anna")
                    prop:value=move || username.get() on:input=move |ev| username.set(event_target_value(&ev)) />
            </label>
            <label class="field" hidden=move || !typed.get()>
                <span class="field__label">{tr("Passwort", "Password")}</span>
                <input type="password" autocomplete="current-password"
                    prop:value=move || password.get() on:input=move |ev| password.set(event_target_value(&ev)) />
            </label>
            <button type="submit" class="button button--primary" disabled=move || busy.get() || !ready()>
                {move || if busy.get() { tr("Einen Moment …", "One moment …") } else { tr("Anmelden", "Sign in") }}
            </button>
            {passkey::supported().then(|| view! {
                <Show when=move || typed.get() fallback=move || view! {
                    <button type="button" class="link-button" on:click=move |_| { error.set(None); typed.set(true); }>
                        {tr("Mit Passwort anmelden", "Sign in with password")}
                    </button>
                }>
                    <button type="button" class="button" on:click=move |_| with_passkey() disabled=move || busy.get()>
                        {tr("Mit Passkey anmelden", "Sign in with passkey")}
                    </button>
                </Show>
            })}
            <p class="muted">
                {tr("Noch kein Konto? Öffne den persönlichen Zugangslink, den du vom Admin bekommen hast. Hast du die App ", "No account yet? Open the personal access link you received from the admin. If you have the app ")}
                {tr("auf dem Home-Bildschirm, lege das Konto im Browser an und melde dich ein paar Minuten später hier an. ", "on your home screen, create the account in the browser and sign in here a few minutes later. ")}
                {tr("Passwort vergessen oder Passkey verloren? Öffne deinen Zugangslink, dort geht es mit dem Wiederherstellungsschlüssel.", "Forgot your password or lost your passkey? Open your access link and use the recovery key there.")}
            </p>
            {move || error.get().map(|e| view! { <p class="banner banner--error" role="alert">{e}</p> })}
        </form>
    }
}

/// For the right of a header: who is signed in, as the way to the account
/// (also where to sign out). A gear without an account.
#[component]
pub fn AccountLink() -> impl IntoView {
    let user = use_context::<Spaces>().map(|s| s.user).unwrap_or_else(|| RwSignal::new(signed_in_user()));
    move || {
        match user.get() {
        Some(user) => {
            let hint = trf!("Angemeldet als {user}, Konto öffnen", "Signed in as {user}, open account");
            view! {
                <a class="account-link" href=SETTINGS_HASH aria-label=hint.clone() title=hint>
                    <span class="account-link__name">{user.clone()}</span>
                    {own_avatar(&user)}
                </a>
            }
            .into_any()
        }
        None => view! {
            <a class="account-link" href=SETTINGS_HASH aria-label=tr("Einstellungen", "Settings") title=tr("Einstellungen", "Settings")>{gear_icon()}</a>
        }
        .into_any(),
    }
    }
}

/// [`AccountLink`] alone at the right of a header.
#[component]
pub fn AccountCorner() -> impl IntoView {
    view! { <div class="account-corner"><AccountLink /></div> }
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

/// How to get into someone else's space.
fn invited_card() -> impl IntoView {
    let user = signed_in_user();
    view! {
        <section class="card start-card stack">
            <h2>{tr("Eingeladen werden", "Getting invited")}</h2>
            <p class="muted">
                {tr("Sag der Person deinen Benutzernamen", "Tell the person your username")} {user.map(|user| view! { ": " <strong>{user}</strong> })}
                {tr(". Lädt sie dich ein, erscheint die Einladung hier und auf der Startseite aller Apps.", ". When they invite you, the invitation appears here and on the home screen of all apps.")}
            </p>
        </section>
    }
}

/// After opening an invitation link of earlier versions.
fn old_link_note(spaces: Spaces) -> impl IntoView {
    move || {
        spaces.old_link.get().then(|| view! {
            <section class="card start-card stack">
                <h2>{tr("Dieser Einladungslink gilt nicht mehr", "This invitation link is no longer valid")}</h2>
                <p class="muted">
                    {tr("Eingeladen wird jetzt mit dem Benutzernamen: Bitte die Person, dich in den Einstellungen noch einmal einzuladen. ", "Invitations now use the username: ask the person to invite you again in the settings. ")}
                    {tr("Die Einladung erscheint dann hier. Warst du schon dabei, bleibt alles, wie es ist.", "The invitation will then appear here. If you were already a member, everything stays as it is.")}
                </p>
                <div>
                    <button type="button" class="button button--ghost" on:click=move |_| spaces.old_link.set(false)>{tr("Verstanden", "Got it")}</button>
                </div>
            </section>
        })
    }
}

/// Without access: a request the admin answers with an access link. `subject`
/// is what the access is for; the link opens the admin area of the hub.
#[component]
pub fn RequestCard(subject: &'static str) -> impl IntoView {
    let name = RwSignal::new(String::new());
    let message = RwSignal::new(String::new());
    let link = RwSignal::new(None::<String>);
    let copied = RwSignal::new(false);
    let submit = move |ev: leptos::ev::SubmitEvent| {
        ev.prevent_default();
        let request = SpaceRequest { name: name.get_untracked(), message: message.get_untracked() };
        let url = request_link(&request, &hub_url());
        link.set(Some(url.clone()));
        copied.set(false);
        let text = trf!("Zugang für {subject}: {}", "Access for {subject}: {}", request.name.trim());
        spawn_local(async move {
            if can_share() {
                match share(tr("Zugang anfragen", "Ask for access"), Some(&text), &url).await {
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
            <h2>{tr("Zugang anfragen", "Ask for access")}</h2>
            <p class="muted">
                {tr("Du bekommst einen Link, den du der Person schickst, die die Apps betreut – z. B. per Signal oder Mail. ", "You get a link to send to the person who looks after the apps – e.g. by Signal or email. ")}
                {tr("Sie schickt dir einen Zugangslink zurück; er gilt für alle Apps.", "They send you back an access link; it is valid for all apps.")}
            </p>
            <label class="field">
                <span class="field__label">{tr("Dein Name", "Your name")}</span>
                <input maxlength=MAX_REQUEST_NAME.to_string() placeholder=tr("z. B. Anna", "e.g. Anna")
                    prop:value=move || name.get()
                    on:input=move |ev| { name.set(event_target_value(&ev)); link.set(None); } />
            </label>
            <label class="field">
                <span class="field__label">{tr("Nachricht (optional)", "Message (optional)")}</span>
                <textarea rows="2" maxlength=MAX_REQUEST_MESSAGE.to_string()
                    prop:value=move || message.get()
                    on:input=move |ev| { message.set(event_target_value(&ev)); link.set(None); }></textarea>
            </label>
            <button type="submit" class="button" disabled=move || name.with(|n| n.trim().is_empty())>{tr("Anfrage teilen", "Share request")}</button>
            {move || link.get().map(|url| view! {
                <div class="stack">
                    <p class="muted">
                        {move || if copied.get() {
                            tr("Der Link ist kopiert. Schick ihn jetzt an die Person, die die Apps betreut:", "The link is copied. Now send it to the person who looks after the apps:")
                        } else {
                            tr("Schick diesen Link an die Person, die die Apps betreut:", "Send this link to the person who looks after the apps:")
                        }}
                    </p>
                    <textarea class="invite-link" readonly rows="3" prop:value=url on:focus=select_on_focus></textarea>
                    <p class="muted">{tr("Der Link enthält nur deinen Namen und die Nachricht, nichts Geheimes.", "The link only contains your name and the message, nothing secret.")}</p>
                </div>
            })}
        </form>
    }
}

/// Everything online on the start page. `on_open` opens the space with this id.
pub fn online_cards<D: Doc>(spaces: Spaces, starter: Starter<D>, on_open: Callback<String>) -> impl IntoView {
    // Only the person's own access link leads to an account.
    let has_access = RwSignal::new(load_own_access().is_some());
    if spaces.user.get_untracked().is_none() && signed_in_user().is_some() {
        spaces.user.set(signed_in_user());
    }
    move || match (has_access.get(), spaces.user.get()) {
        (true, Some(_)) => view! {
            // Two stacks, not four grid cells: the cards differ a lot in
            // height, and in a grid row the short ones leave holes.
            <div class="start-stack">
                <super::access::AccessCard />
                {old_link_note(spaces)}
                {own_waiting_cards(spaces, false, on_open)}
                {move || spaces_card(spaces.list.with(|l| l.spaces.clone()), on_open)}
                {create_card(spaces, starter, on_open)}
                {copy_card(spaces, starter, on_open)}
            </div>
            <div class="start-stack">
                {invited_card()}
            </div>
        }
        .into_any(),
        // The access is gone, the account still signed in: signing in brings it back.
        (false, Some(_)) => view! {
            <NameSignIn on_signed_in=move |user: String| {
                has_access.set(true);
                spaces.signed_in(user);
            } />
        }
        .into_any(),
        // Nobody is signed in: the start page shows the local way instead.
        (_, None) => ().into_any(),
    }
}
