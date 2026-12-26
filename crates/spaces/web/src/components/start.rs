//! The online part of an app's start page: the account's spaces,
//! creating a new one, the invitations that wait. And the forms with which the
//! hub signs people in, creates accounts and sends requests for access.

use leptos::prelude::*;
use leptos::task::spawn_local;
use spaces_core::Error;
use spaces_core::account::{MAX_USERNAME, new_password_problem};
use spaces_core::crypto::{new_random_key, random_key_params};
use spaces_core::device::KnownSpace;
use spaces_core::links::{DeviceAccess, MAX_REQUEST_MESSAGE, MAX_REQUEST_NAME, SpaceRequest, request_link};
use spaces_core::space::{MAX_NAME, copy_name, create_space_with, new_space_id};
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
                    self.error.try_set(Some("Der Zugang gilt nicht (mehr). Bitte um einen neuen Zugangslink.".into()));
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
                <span class="field__label">"Name"</span>
                <input maxlength=MAX_NAME.to_string() placeholder=format!("z. B. {}", app().words.example)
                    prop:value=move || self.name.get()
                    on:input=move |ev| { self.typed.set(true); self.name.set(event_target_value(&ev)); } />
                <span class="field__hint">"Der Name ist nicht verschlüsselt: Der Admin sieht ihn, andere mit einem Zugang nur direkt im Daten-Repository bei GitHub. Der Inhalt ist verschlüsselt."</span>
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
    let words = app().words;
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
            <h2>{format!("{} anlegen", capitalize(words.a_new_space))}</h2>
            <p class="muted">
                "Für dich allein oder zum Teilen: Andere lädst du danach in den Einstellungen ein. Die App verschlüsselt "
                {words.content} " auf deinem Gerät mit einem eigenen Schlüssel, der in deinem Konto liegt – "
                "niemand sonst kann die Daten lesen, auch nicht der Admin."
            </p>
            {new.name_field()}
            {starter.option.map(|label| view! {
                <label class="checkbox">
                    <input type="checkbox" prop:checked=move || option.get() on:change=move |ev| option.set(event_target_checked(&ev)) />
                    {label}
                </label>
            })}
            {new.button("Anlegen", "Lege an …")}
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
            <h2>{app().words.space} " kopieren"</h2>
            <p class="muted">
                "Die Kopie gehört nur dir. Wer beim Original dabei ist und frühere Versionen kommen nicht mit."
            </p>
            <label class="field">
                <span class="field__label">"Original"</span>
                <select on:change=move |ev| chosen.set(Some(event_target_value(&ev)))>{options}</select>
            </label>
            {new.name_field()}
            {new.button("Kopieren", "Kopiere …")}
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
        Mode::Checking => "Lade …".to_owned(),
        Mode::Create if !passkey::supported() => "Ein Konto braucht einen Passkey, und dieser Browser kann keine. Öffne den \
            Zugangslink in einem aktuellen Browser, z. B. Safari oder Chrome."
            .to_owned(),
        Mode::Create => "Wähl einen Benutzernamen und leg einen Passkey an: Auf einem neuen Gerät \
            meldest du dich damit an, mit Face ID, Fingerabdruck oder PIN, ohne Passwort und ohne Link. Dein Konto merkt \
            sich die Schlüssel all deiner Bereiche. Niemand sonst kann es lesen, auch der Admin nicht."
            .to_owned(),
        Mode::Recover if by_password.get() => "Mit deinem Wiederherstellungsschlüssel setzt du ein neues Passwort. Das geht \
            nur bei Konten, die noch eines haben."
            .to_owned(),
        Mode::Recover if proven.with(Option::is_some) => "Der Schlüssel stimmt. Leg jetzt einen neuen Passkey an; ein \
            Passwort hat dein Konto danach nicht mehr."
            .to_owned(),
        Mode::Recover => "Passwort vergessen oder Passkey verloren? Mit deinem Wiederherstellungsschlüssel legst du einen \
            neuen Passkey an. Du findest den Schlüssel dort, wo du ihn aufgeschrieben hast."
            .to_owned(),
        Mode::SignIn => match owner.get() {
            Some(name) => format!("Dein Zugang gehört zum Konto «{name}». Melde dich damit an."),
            None => "Melde dich mit deinem Konto an. Dieser Zugang wird dann Teil davon, \
                z. B. ein neuer Link, weil der alte abgelaufen ist."
                .to_owned(),
        },
    }
    };
    let checking = move || mode.get() == Mode::Checking;
    let form = move || {
        view! {
            <form class="card start-card setup" on:submit=submit>
                <h2>{move || match mode.get() {
                    Mode::Create => "Konto anlegen",
                    Mode::Recover => "Konto wiederherstellen",
                    _ => "Anmelden",
                }}</h2>
                <p class="muted">{intro}</p>
                <label class="field" hidden=move || checking() || (mode.get() == Mode::SignIn && !typed.get()) || (owner.with(Option::is_some) && !recovering())>
                    <span class="field__label">"Benutzername"</span>
                    <input autocomplete="username" autocapitalize="none" spellcheck="false"
                        maxlength=MAX_USERNAME.to_string() placeholder="z. B. anna"
                        prop:value=move || username.get() on:input=move |ev| { username.set(event_target_value(&ev)); proven.set(None); } />
                    <Show when=is_taken><span class="field__error">"Diesen Benutzernamen gibt es schon."</span></Show>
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
                            prop:value=move || recovery_key.get() on:input=move |ev| { recovery_key.set(event_target_value(&ev)); proven.set(None); } />
                    </label>
                </Show>
                <label class="field" hidden=move || checking() || creating() || (mode.get() == Mode::SignIn && !typed.get()) || (recovering() && !by_password.get())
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
                        "Für den Fall, dass du nicht mehr hineinkommst, bekommt dein Konto einen Wiederherstellungsschlüssel: "
                        "Du siehst ihn gleich nach dem Anlegen. Ohne Passkey und "
                        "ihn kommt niemand mehr an deine Bereiche."
                    </p>
                </Show>
                <button type="submit" class="button button--primary" hidden=checking disabled=move || busy.get() || !ready()>
                    {move || if busy.get() {
                        "Einen Moment …"
                    } else {
                        match mode.get() {
                            Mode::Create => "Konto mit Passkey anlegen",
                            Mode::Recover if by_password.get() => "Passwort setzen und anmelden",
                            Mode::Recover if proven.with(Option::is_some) => "Neuen Passkey anlegen",
                            Mode::Recover => "Weiter",
                            _ => "Anmelden",
                        }
                    }}
                </button>
                <Show when=move || mode.get() == Mode::SignIn && !typed.get() && has.get().0>
                    <button type="button" class="link-button" on:click=move |_| { error.set(None); typed.set(true); }>
                        "Mit Passwort anmelden"
                    </button>
                </Show>
                <Show when=move || mode.get() == Mode::SignIn && typed.get() && has.get().1 && passkey::supported()>
                    <button type="button" class="button" on:click=move |_| sign_in_passkey() disabled=move || busy.get()>
                        "Mit Passkey anmelden"
                    </button>
                </Show>
                <Show when=move || recovering() && passkey::supported()>
                    <button type="button" class="link-button" on:click=move |_| { error.set(None); by_password.update(|p| *p = !*p); }>
                        {move || if by_password.get() { "Lieber einen Passkey anlegen" } else { "Lieber ein neues Passwort setzen" }}
                    </button>
                </Show>
                <Show when=move || matches!(mode.get(), Mode::SignIn | Mode::Recover)>
                    <button type="button" class="link-button" on:click=forgot>
                        {move || if recovering() { "Zurück zur Anmeldung" } else { "Kommst du nicht hinein? Wiederherstellen" }}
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
    };
    move || {
        match made.get() {
        None => form().into_any(),
        Some((user, key)) => view! {
            <section class="card start-card stack">
                <h2>"Schreib diesen Schlüssel auf"</h2>
                <p class="muted">
                    "Dein Konto ist angelegt. Verlierst du deinen Passkey, kommst du nur mit diesem "
                    "Wiederherstellungsschlüssel wieder hinein. Schreib ihn am besten auf Papier und gib ihn niemandem. "
                    "Unter «Konto» kannst du ihn wieder anzeigen."
                </p>
                {recovery_key_view(key)}
                <div>
                    <button type="button" class="button button--primary" on:click=move |_| on_signed_in.run(user.clone())>
                        "Ich habe ihn aufgeschrieben"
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
    "Am besten lässt du deinen Passwortmanager (z. B. den des Browsers oder des Handys) ein Passwort erzeugen und \
     speichern. Sonst: mindestens 16 Zeichen, z. B. vier zufällige Wörter. Weil man sich damit auf jedem Gerät \
     anmeldet, prüft die App, dass es schwer zu erraten ist."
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
            <h2>"Anmelden"</h2>
            <p class="muted">{move || if typed.get() {
                "Mit Benutzername und Passwort deines Kontos, für alle Apps."
            } else {
                "Mit deinem Passkey, für alle Apps."
            }}</p>
            <label class="field" hidden=move || !typed.get()>
                <span class="field__label">"Benutzername"</span>
                <input autocomplete="username" autocapitalize="none" spellcheck="false"
                    maxlength=MAX_USERNAME.to_string() placeholder="z. B. anna"
                    prop:value=move || username.get() on:input=move |ev| username.set(event_target_value(&ev)) />
            </label>
            <label class="field" hidden=move || !typed.get()>
                <span class="field__label">"Passwort"</span>
                <input type="password" autocomplete="current-password"
                    prop:value=move || password.get() on:input=move |ev| password.set(event_target_value(&ev)) />
            </label>
            <button type="submit" class="button button--primary" disabled=move || busy.get() || !ready()>
                {move || if busy.get() { "Einen Moment …" } else { "Anmelden" }}
            </button>
            {passkey::supported().then(|| view! {
                <Show when=move || typed.get() fallback=move || view! {
                    <button type="button" class="link-button" on:click=move |_| { error.set(None); typed.set(true); }>
                        "Mit Passwort anmelden"
                    </button>
                }>
                    <button type="button" class="button" on:click=move |_| with_passkey() disabled=move || busy.get()>
                        "Mit Passkey anmelden"
                    </button>
                </Show>
            })}
            <p class="muted">
                "Noch kein Konto? Öffne den persönlichen Zugangslink, den du vom Admin bekommen hast. Hast du die App "
                "auf dem Home-Bildschirm, lege das Konto im Browser an und melde dich ein paar Minuten später hier an. "
                "Passwort vergessen oder Passkey verloren? Öffne deinen Zugangslink, dort geht es mit dem Wiederherstellungsschlüssel."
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
            let hint = format!("Angemeldet als {user}, Konto öffnen");
            view! {
                <a class="account-link" href=SETTINGS_HASH aria-label=hint.clone() title=hint>
                    <span class="account-link__name">{user.clone()}</span>
                    {own_avatar(&user)}
                </a>
            }
            .into_any()
        }
        None => view! {
            <a class="account-link" href=SETTINGS_HASH aria-label="Einstellungen" title="Einstellungen">{gear_icon()}</a>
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
            <h2>"Eingeladen werden"</h2>
            <p class="muted">
                "Sag der Person deinen Benutzernamen" {user.map(|user| view! { ": " <strong>{user}</strong> })}
                ". Lädt sie dich ein, erscheint die Einladung hier und auf der Startseite aller Apps."
            </p>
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
                    "Eingeladen wird jetzt mit dem Benutzernamen: Bitte die Person, dich in den Einstellungen noch einmal einzuladen. "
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
