//! The pages about the account: settings, signing in and asking for access.
//! The hub shows them, and so does every app itself (see [`AppShell`]): an
//! app installed on its own never has to leave for them.

use leptos::prelude::*;
use leptos::task::spawn_local;
use spaces_core::AppMode;

use super::access::AccessCard;
use super::settings::{AccountSettings, SignOutCard};
use super::start::{AccountForm, NameSignIn, RequestCard};
use crate::account::signed_in_user;
use crate::browser::{location_hash, replace_url, window};
use crate::config::{SpaceApp, app};
use crate::device::load_own_access;
use crate::mode::{ModeCard, REQUEST_HASH, SETTINGS_HASH, SIGN_IN_HASH, SPACE_HASH, mode_of};
use crate::state::{fill_space_lists, path_only};

/// The frame of these pages.
#[component]
pub fn AccountPage(title: &'static str, #[prop(into)] on_back: Callback<()>, children: Children) -> impl IntoView {
    view! {
        <main class="screen admin settings">
            <header class="admin__header">
                <button type="button" class="button button--ghost" on:click=move |_| on_back.run(())>"← Zurück"</button>
                <h1>{title}</h1>
            </header>
            {children()}
        </main>
    }
}

/// Which build of the app this is, small at the end of the settings. The number comes from
/// `scripts/build-app.sh`; `trunk serve` and `trunk build` alone give none.
#[component]
fn VersionNote() -> impl IntoView {
    view! { <p class="version-note">"Version "{option_env!("APP_VERSION").unwrap_or("ohne Nummer (Entwicklung)")}</p> }
}

/// The settings of what is open in the app, for a page of their own: the
/// open space offers them (see `workspace::offer_space_settings`).
#[derive(Clone, Copy)]
pub struct SpaceSettings {
    pub(super) view: RwSignal<Option<ViewFn>>,
    /// Closes the page of settings: back to the app underneath.
    pub(super) close: Callback<()>,
}

/// Back from the settings to the app, where they lead to something there.
pub fn close_settings() {
    if let Some(settings) = use_context::<SpaceSettings>() {
        settings.close.run(());
    }
}

/// The settings of the space that is open in the app.
#[component]
fn SpacePage(settings: SpaceSettings) -> impl IntoView {
    view! {
        <AccountPage title="Einstellungen" on_back=settings.close>
            {move || settings.view.get().map(|view| view.run())}
            <VersionNote />
        </AccountPage>
    }
}

/// How `apps` work on this device, and the account. `children` come before signing out.
#[component]
pub fn SettingsPage(
    apps: Vec<&'static SpaceApp>,
    #[prop(into)] on_back: Callback<()>,
    #[prop(optional)] children: Option<Children>,
) -> impl IntoView {
    let title = if signed_in_user().is_some() { "Konto" } else { "Einstellungen" };
    view! {
        <AccountPage title on_back>
            <ModeCard apps />
            <AccessCard always=true />
            <AccountSettings app=app() />
            {children.map(|children| children())}
            <SignOutCard />
            <VersionNote />
        </AccountPage>
    }
}

/// Asking for access, for those who have none.
#[component]
pub fn RequestPage(#[prop(into)] on_back: Callback<()>) -> impl IntoView {
    view! {
        <AccountPage title="Zugang anfragen" on_back>
            <RequestCard subject="alle Apps" />
            <p class="muted">"Schon ein Konto? " <a href=SIGN_IN_HASH>"Anmelden"</a></p>
        </AccountPage>
    }
}

/// Signing in with username and password; with an access link just opened,
/// creating the account (or signing in with the link's token). Leads to `next` afterwards.
#[component]
pub fn SignInPage(
    #[prop(into)] welcomed: Signal<bool>,
    next: String,
    #[prop(into)] on_back: Callback<()>,
) -> impl IntoView {
    let has_access = move || welcomed.get() || load_own_access().is_some();
    let done = Callback::new(move |_user: String| {
        let next = next.clone();
        spawn_local(async move {
            fill_space_lists().await;
            let _ = window().location().replace(&next);
        });
    });
    view! {
        <AccountPage title="Anmelden" on_back>
            {move || {
                if signed_in_user().is_some() {
                    view! {
                        <p class="banner">"Du bist schon angemeldet als " <strong>{signed_in_user()}</strong> "."</p>
                        // A new access link, opened while signed in.
                        <AccessCard />
                    }
                    .into_any()
                } else if has_access() {
                    view! {
                        <Show when=move || welcomed.get()>
                            <p class="banner" role="status">"Dein Zugang ist gespeichert, für alle Apps."</p>
                        </Show>
                        <AccountForm on_signed_in=done />
                    }
                    .into_any()
                } else {
                    view! {
                        <NameSignIn on_signed_in=done />
                        // For those who have no link yet.
                        <RequestCard subject="alle Apps" />
                    }
                    .into_any()
                }
            }}
        </AccountPage>
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Page {
    /// The settings of the open space.
    Space,
    /// The account.
    Settings,
    SignIn,
    Request,
}

fn page() -> Option<Page> {
    match location_hash().as_str() {
        SPACE_HASH => Some(Page::Space),
        SETTINGS_HASH => Some(Page::Settings),
        SIGN_IN_HASH => Some(Page::SignIn),
        REQUEST_HASH => Some(Page::Request),
        _ => None,
    }
}

/// What the app was started with; it starts anew when one of them changed.
fn basis() -> (AppMode, Option<String>) {
    (mode_of(app()), signed_in_user())
}

/// Around an app: shows the account's pages in its place. The app stays as it
/// is underneath, with everything that is open or half typed.
#[component]
pub fn AppShell(children: Children) -> impl IntoView {
    let current = RwSignal::new(page());
    let scrolled = StoredValue::new(0.0);
    let started = StoredValue::new(basis());
    // Opened from the app itself: closing goes back, so no second entry of the app stays behind.
    let opened_here = StoredValue::new(false);
    let show = move |next: Option<Page>| {
        let before = current.get_untracked();
        if before == next {
            return;
        }
        if before.is_none() {
            scrolled.set_value(window().scroll_y().unwrap_or_default());
        }
        if next.is_none() && started.with_value(|s| *s != basis()) {
            let _ = window().location().assign(&path_only());
            return;
        }
        current.set(next);
        window().scroll_to_with_x_and_y(0.0, if next.is_none() { scrolled.get_value() } else { 0.0 });
    };
    let listener = window_event_listener_untyped("hashchange", move |_| {
        opened_here.set_value(current.get_untracked().is_none() && page().is_some());
        show(page());
    });
    on_cleanup(move || listener.remove());
    let leave = Callback::new(move |()| {
        if opened_here.get_value() && window().history().is_ok_and(|h| h.back().is_ok()) {
            return;
        }
        replace_url(&path_only());
        show(None);
    });
    let space = SpaceSettings { view: RwSignal::new(None), close: leave };
    provide_context(space);
    // Loaded with the page of a space: the app shows until the space is open.
    let offered = Memo::new(move |_| space.view.with(Option::is_some));
    let shown = Memo::new(move |_| current.get().filter(|page| *page != Page::Space || offered.get()));
    // The space is gone: its settings do not wait for the next one.
    Effect::new(move |before: Option<bool>| {
        let now = offered.get();
        if before == Some(true) && !now && current.get_untracked() == Some(Page::Space) {
            replace_url(&path_only());
            show(None);
        }
        now
    });
    view! {
        <div style:display=move || if shown.get().is_some() { "none" } else { "contents" }>{children()}</div>
        {move || shown.get().map(|page| match page {
            Page::Space => view! { <SpacePage settings=space /> }.into_any(),
            Page::Settings => view! { <SettingsPage apps=vec![app()] on_back=leave /> }.into_any(),
            Page::SignIn => view! { <SignInPage welcomed=false next=path_only() on_back=leave /> }.into_any(),
            Page::Request => view! { <RequestPage on_back=leave /> }.into_any(),
        })}
    }
}
