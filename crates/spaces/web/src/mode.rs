//! Whether an app works online or with a file on this device: chosen per app
//! in the hub's settings, kept on this device. The app's start page shows only
//! the chosen way. While nobody is signed in, every app works locally.

use leptos::prelude::*;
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

fn chosen_mode(app: &SpaceApp) -> AppMode {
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

/// Where the hub signs people in, and where they ask for access; from an app,
/// it leads back there afterwards.
pub const SIGN_IN_HASH: &str = "#anmelden";
pub const REQUEST_HASH: &str = "#zugang";

/// The page of the hub at `hash`, opened from the running app.
pub fn hub_link(hash: &str) -> String {
    format!("/{hash}/{}", app().data_dir)
}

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
                            "Dieser Einladungslink gilt nicht mehr: Eingeladen wird jetzt mit dem Benutzernamen. Melde dich "
                            "an und bitte die Person, dich noch einmal einzuladen."
                        </p>
                    })}
                    <p>
                        <strong>"Du arbeitest lokal, ohne Konto."</strong>
                        " Mit einem Konto hast du alles verschlüsselt auf allen Geräten und kannst es mit anderen teilen."
                    </p>
                    <div class="button-row">
                        <a class="button" href=hub_link(SIGN_IN_HASH)>"Anmelden"</a>
                        <a class="button button--ghost" href=hub_link(REQUEST_HASH)>"Zugang anfragen"</a>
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
                        AppMode::Online => "Lieber mit einer Datei auf diesem Gerät arbeiten? Stell die App in den ",
                        AppMode::Local => "Diese App arbeitet lokal, nur mit Dateien auf diesem Gerät. Stell sie in den ",
                    }}
                    <a href="/#einstellungen">"Einstellungen"</a>
                    {move || match mode.get() {
                        AppMode::Online => " auf lokal.",
                        AppMode::Local => " auf online, um sie auf allen Geräten oder mit anderen zu nutzen.",
                    }}
                </p>
            }
        })
    }
}

/// In the hub's settings: a switch for each of `apps`, on is online. Without
/// an account there is nothing to switch.
#[component]
pub fn ModeCard(apps: &'static [&'static SpaceApp]) -> impl IntoView {
    if signed_in_user().is_none() {
        return view! {
            <section class="card stack">
                <h2>"Online oder lokal"</h2>
                <p class="muted">
                    "Ohne Konto arbeiten alle Apps lokal, mit Dateien auf diesem Gerät. Angemeldet wählst du hier für jede "
                    "App, ob sie online arbeitet."
                </p>
                <div class="button-row">
                    <a class="button" href=SIGN_IN_HASH>"Anmelden"</a>
                    <a class="button button--ghost" href=REQUEST_HASH>"Zugang anfragen"</a>
                </div>
            </section>
        }
        .into_any();
    }
    let failed = RwSignal::new(false);
    let rows = apps
        .iter()
        .map(|&app| {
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
                            <strong>{app.title}</strong>
                            <span class="muted switch-row__state">
                                {move || if online.get() { "Online" } else { "Lokal, mit einer Datei" }}
                            </span>
                        </span>
                        <input type="checkbox" role="switch" class="switch" aria-label=format!("{} online", app.title)
                            prop:checked=move || online.get() on:change=toggle />
                    </label>
                </li>
            }
        })
        .collect_view();
    view! {
        <section class="card stack">
            <h2>"Online arbeiten"</h2>
            <p class="muted">
                "Ein: verschlüsselt gespeichert, auf allen deinen Geräten und zum Teilen. Aus: eine Datei auf diesem Gerät. "
                "Umstellen löscht nichts und gilt nur für dieses Gerät."
            </p>
            <ul class="space-overview">{rows}</ul>
            <Show when=move || failed.get()>
                <p class="banner banner--error" role="alert">"Der Browser konnte die Wahl nicht speichern."</p>
            </Show>
        </section>
    }
    .into_any()
}
