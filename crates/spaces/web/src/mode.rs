//! Whether an app works online or with a file on this device: chosen per app
//! in the hub's settings, kept on this device. The app's start page shows only
//! the chosen way.

use leptos::prelude::*;
use spaces_core::{AppMode, SpaceApp};

use crate::browser::{load_setting, store_setting};
use crate::config::app;

/// Not under the app's own prefix: the choice belongs to the device and outlives signing out.
fn mode_key(app: &SpaceApp) -> String {
    format!("spaces:mode:{}", app.storage_prefix)
}

/// How `app` works on this device.
pub fn mode_of(app: &SpaceApp) -> AppMode {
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

/// The mode of the running app, for its start page. Follows a change made in
/// the settings, in another tab or before coming back to this page.
pub fn use_mode() -> RwSignal<AppMode> {
    let mode = RwSignal::new(mode_of(app()));
    for event in ["storage", "pageshow"] {
        let listener = window_event_listener_untyped(event, move |_| {
            let now = mode_of(app());
            if mode.get_untracked() != now {
                mode.set(now);
            }
        });
        on_cleanup(move || listener.remove());
    }
    mode
}

/// Below the start page: the other way exists too, and where to choose it.
#[component]
pub fn ModeNote(mode: RwSignal<AppMode>) -> impl IntoView {
    view! {
        <p class="muted mode-note">
            {move || match mode.get() {
                AppMode::Online => "Lieber ohne Konto, mit einer Datei auf diesem Gerät? Stell die App in den ",
                AppMode::Local => "Diese App arbeitet lokal, nur mit Dateien auf diesem Gerät. Stell sie in den ",
            }}
            <a href="/#einstellungen">"Einstellungen"</a>
            {move || match mode.get() {
                AppMode::Online => " auf «Lokal».",
                AppMode::Local => " auf «Online», um sie auf allen Geräten oder mit anderen zu nutzen.",
            }}
        </p>
    }
}

/// In the hub's settings: online or local, for each of `apps`.
#[component]
pub fn ModeCard(apps: &'static [&'static SpaceApp]) -> impl IntoView {
    let failed = RwSignal::new(false);
    let rows = apps
        .iter()
        .map(|&app| {
            let mode = RwSignal::new(mode_of(app));
            let choice = move |value: AppMode, label: &'static str| {
                view! {
                    <button type="button" class="button" class:button--selected=move || mode.get() == value
                        aria-pressed=move || (mode.get() == value).to_string()
                        on:click=move |_| {
                            let stored = set_mode(app, value);
                            failed.set(!stored);
                            if stored {
                                mode.set(value);
                            }
                        }>
                        {label}
                    </button>
                }
            };
            view! {
                <li class="space-overview__item">
                    <strong>{app.title}</strong>
                    <div class="button-row" role="group" aria-label=app.title>
                        {choice(AppMode::Online, "Online")}
                        {choice(AppMode::Local, "Lokal")}
                    </div>
                </li>
            }
        })
        .collect_view();
    view! {
        <section class="card stack">
            <h2>"Online oder lokal"</h2>
            <p class="muted">
                "Online: verschlüsselt gespeichert, auf allen deinen Geräten und zum Teilen, mit Konto. "
                "Lokal: eine Datei auf diesem Gerät, ohne Konto. Jede App zeigt dann nur das Gewählte. "
                "Umstellen löscht nichts und gilt nur für dieses Gerät."
            </p>
            <ul class="space-overview">{rows}</ul>
            <Show when=move || failed.get()>
                <p class="banner banner--error" role="alert">"Der Browser konnte die Wahl nicht speichern."</p>
            </Show>
        </section>
    }
}
