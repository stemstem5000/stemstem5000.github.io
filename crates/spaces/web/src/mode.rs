//! Whether an app works online or with a file on this device: chosen in the
//! settings for the apps that offer it (`SpaceApp::local_choice`), kept on this
//! device; the others are online. While nobody is signed in, every app works locally.

use leptos::prelude::*;
use spaces_core::lang::tr;
use spaces_core::trf;
use spaces_core::{AppMode, SpaceApp};

use crate::account::signed_in_user;
use crate::browser::{load_setting, store_setting};
use crate::config::app;
use crate::state::Spaces;

/// Not under the app's own prefix: the choice belongs to the device and outlives signing out.
fn mode_key(app: &SpaceApp) -> String {
    format!("spaces:mode:{}", app.storage_prefix)
}

/// How `app` works on this device: as chosen, but always locally while nobody
/// is signed in.
pub fn mode_of(app: &SpaceApp) -> AppMode {
    if signed_in_user().is_none() { AppMode::Local } else { chosen_mode(app) }
}

/// Online for an app without a choice, also where it was set to local before the choice was taken away.
fn chosen_mode(app: &SpaceApp) -> AppMode {
    if !app.local_choice {
        return AppMode::Online;
    }
    AppMode::from_setting(load_setting(&mode_key(app)).as_deref())
}

/// False if it could not be stored.
pub fn set_mode(app: &SpaceApp, mode: AppMode) -> bool {
    store_setting(&mode_key(app), mode.as_setting())
}

/// Whether the running app works online.
pub fn is_online() -> bool {
    mode_of(app()) == AppMode::Online
}

/// The mode of the running app, for its start page. Follows signing in and
/// out, and a change made in the hub, in another tab or before coming back to
/// this page.
pub fn use_mode(spaces: Spaces) -> Signal<AppMode> {
    let chosen = RwSignal::new(chosen_mode(app()));
    for event in ["storage", "pageshow"] {
        let listener = window_event_listener_untyped(event, move |_| {
            let now = chosen_mode(app());
            if chosen.get_untracked() != now {
                chosen.set(now);
            }
            match signed_in_user() {
                Some(user) if spaces.user.get_untracked().as_ref() != Some(&user) => spaces.signed_in(user),
                None if spaces.user.with_untracked(Option::is_some) => spaces.user.set(None),
                _ => {}
            }
        });
        on_cleanup(move || listener.remove());
    }
    Memo::new(move |_| if spaces.user.with(Option::is_none) { AppMode::Local } else { chosen.get() }).into()
}

/// The pages of the account, in the hub and in every app (see `components::account_pages`).
/// The account and how the app works on this device.
pub const SETTINGS_HASH: &str = "#einstellungen";
/// The settings of the open space.
pub const SPACE_HASH: &str = "#bereich";
pub const SIGN_IN_HASH: &str = "#anmelden";
pub const REQUEST_HASH: &str = "#zugang";

/// On top of the start page while nobody is signed in: that the app works
/// locally, and how to work online.
#[component]
pub fn SignedOutNote(spaces: Spaces) -> impl IntoView {
    move || {
        spaces.user.with(Option::is_none).then(|| {
            view! {
                <section class="card start-card signed-out">
                    {move || spaces.old_link.get().then(|| view! {
                        <p class="banner">
                            {tr("Dieser Einladungslink gilt nicht mehr: Eingeladen wird jetzt mit dem Benutzernamen. Melde dich ", "This invitation link is no longer valid: invitations now use the username. Sign ")}
                            {tr("an und bitte die Person, dich noch einmal einzuladen.", "in and ask the person to invite you again.")}
                        </p>
                    })}
                    <p>
                        <strong>{tr("Du arbeitest lokal, ohne Konto.", "You are working locally, without an account.")}</strong>
                        {tr(" Mit einem Konto hast du alles verschlüsselt auf allen Geräten und kannst es mit anderen teilen.", " With an account you have everything encrypted on all devices and can share it with others.")}
                    </p>
                    <div class="button-row">
                        <a class="button" href=SIGN_IN_HASH>{tr("Anmelden", "Sign in")}</a>
                        <a class="button button--ghost" href=REQUEST_HASH>{tr("Zugang anfragen", "Ask for access")}</a>
                    </div>
                </section>
            }
        })
    }
}

/// Below the start page of someone signed in: the other way exists too, and where to choose it.
#[component]
pub fn ModeNote(spaces: Spaces, #[prop(into)] mode: Signal<AppMode>) -> impl IntoView {
    move || {
        spaces.user.with(Option::is_some).then(|| {
            view! {
                <p class="muted mode-note">
                    {move || match mode.get() {
                        AppMode::Online => tr("Lieber mit einer Datei auf diesem Gerät arbeiten? Stell die App unter ", "Would you rather work with a file on this device? Set the app under "),
                        AppMode::Local => tr("Diese App arbeitet lokal, nur mit Dateien auf diesem Gerät. Stell sie unter ", "This app works locally, only with files on this device. Set it under "),
                    }}
                    <a href=SETTINGS_HASH>{tr("Konto", "Account")}</a>
                    {move || match mode.get() {
                        AppMode::Online => tr(" auf lokal.", " to local."),
                        AppMode::Local => tr(" auf online, um sie auf allen Geräten oder mit anderen zu nutzen.", " to online to use it on all devices or with others."),
                    }}
                </p>
            }
        })
    }
}

/// In the settings: a switch for each of `apps` (in an app only itself) that offers the
/// choice, on is online. Without an account there is nothing to switch.
#[component]
pub fn ModeCard(apps: Vec<&'static SpaceApp>) -> impl IntoView {
    if signed_in_user().is_none() {
        return view! {
            <section class="card stack">
                <h2>{tr("Online oder lokal", "Online or local")}</h2>
                <p class="muted">
                    {tr("Ohne Konto arbeiten alle Apps lokal, mit Dateien auf diesem Gerät. Angemeldet arbeiten sie online; ", "Without an account all apps work locally, with files on this device. Signed in, they work online; ")}
                    {tr("Budget und Finanzen kannst du auch dann auf lokal stellen.", "you can still set Budget and Finances to local.")}
                </p>
                <div class="button-row">
                    <a class="button" href=SIGN_IN_HASH>{tr("Anmelden", "Sign in")}</a>
                    <a class="button button--ghost" href=REQUEST_HASH>{tr("Zugang anfragen", "Ask for access")}</a>
                </div>
            </section>
        }
        .into_any();
    }
    let apps: Vec<_> = apps.into_iter().filter(|app| app.local_choice).collect();
    if apps.is_empty() {
        return ().into_any();
    }
    let failed = RwSignal::new(false);
    let rows = apps
        .into_iter()
        .map(|app| {
            let online = RwSignal::new(mode_of(app) == AppMode::Online);
            let toggle = move |ev: leptos::ev::Event| {
                let on = event_target_checked(&ev);
                let stored = set_mode(app, if on { AppMode::Online } else { AppMode::Local });
                failed.set(!stored);
                online.set(on);
                if !stored {
                    online.set(!on);
                }
            };
            view! {
                <li>
                    <label class="space-overview__item switch-row">
                        <span>
                            <strong>{app.title()}</strong>
                            <span class="muted switch-row__state">
                                {move || if online.get() { tr("Online", "Online") } else { tr("Lokal, mit einer Datei", "Local, with a file") }}
                            </span>
                        </span>
                        <input type="checkbox" role="switch" class="switch" aria-label=trf!("{} online", "{} online", app.title())
                            prop:checked=move || online.get() on:change=toggle />
                    </label>
                </li>
            }
        })
        .collect_view();
    view! {
        <section class="card stack">
            <h2>{tr("Online arbeiten", "Work online")}</h2>
            <p class="muted">
                {tr("Ein: verschlüsselt gespeichert, auf allen deinen Geräten und zum Teilen. Aus: eine Datei auf diesem Gerät. ", "On: stored encrypted, on all your devices and ready to share. Off: a file on this device. ")}
                {tr("Umstellen löscht nichts und gilt nur für dieses Gerät.", "Switching deletes nothing and only applies to this device.")}
            </p>
            <ul class="space-overview">{rows}</ul>
            <Show when=move || failed.get()>
                <p class="banner banner--error" role="alert">{tr("Der Browser konnte die Wahl nicht speichern.", "The browser could not store the choice.")}</p>
            </Show>
        </section>
    }
    .into_any()
}
