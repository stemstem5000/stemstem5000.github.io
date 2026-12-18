//! Home screen in the browser: a Leptos view of the apps in `hub-core`, and
//! at `#admin` an overview of the spaces of every app.

use hub_core::{APPS, FOOTER, INSTALL, INSTALL_NOTE, INSTALL_TITLE};
use leptos::prelude::*;
use spaces_web::SpaceApp;
use spaces_web::browser::{location_hash, replace_url, window};
use spaces_web::components::admin::SpaceOverview;

/// The apps with shared spaces, in the order of the home screen.
const SPACE_APPS: [&SpaceApp; 3] = [&budget_core::SPACE_APP, &finanzapp_core::SPACE_APP, &mahlzeiten_core::SPACE_APP];

fn main() {
    console_error_panic_hook::set_once();
    mount_to_body(Root);
}

fn is_admin() -> bool {
    location_hash() == "#admin"
}

#[component]
fn Root() -> impl IntoView {
    let admin = RwSignal::new(is_admin());
    let listener = window_event_listener_untyped("hashchange", move |_| admin.set(is_admin()));
    on_cleanup(move || listener.remove());
    let leave = move || {
        replace_url(&window().location().pathname().unwrap_or_default());
        admin.set(false);
    };
    move || if admin.get() { view! { <Admin on_back=leave /> }.into_any() } else { view! { <Home /> }.into_any() }
}

/// All spaces of all apps in the data repository. Names are encrypted, so it
/// shows when each was last changed and the name this device knows.
#[component]
fn Admin(#[prop(into)] on_back: Callback<()>) -> impl IntoView {
    let token = RwSignal::new(String::new());
    let refresh = RwSignal::new(0u32);
    let back = move |_| on_back.run(());
    view! {
        <main class="screen admin">
            <header class="admin__header">
                <button type="button" class="button button--ghost" on:click=back>"← Zurück"</button>
                <h1>"Admin"</h1>
            </header>
            <p class="muted">
                "Alle Bereiche aller Apps im Daten-Repository. Namen sind verschlüsselt: Du siehst das Datum der letzten "
                "Änderung und den Namen, falls dieses Gerät den Bereich kennt. Lange Unverändertes ohne bekannten Namen "
                "ist meist ein vergessener Versuch. Wer dabei ist, kann einen Bereich auch selbst unter «Mehr» löschen. "
                "Zugangslinks erstellst du in jeder App unter " <code>"#admin"</code> "."
            </p>
            <label class="field">
                <span class="field__label">"Token (leer: der Zugang dieses Geräts)"</span>
                <input type="password" autocomplete="off" spellcheck="false"
                    placeholder=if cfg!(debug_assertions) { "Entwicklung: dev" } else { "github_pat_…" }
                    prop:value=move || token.get() on:input=move |ev| token.set(event_target_value(&ev)) />
            </label>
            <div class="button-row">
                <button type="button" class="button" on:click=move |_| refresh.update(|n| *n += 1)>"Alle anzeigen"</button>
            </div>
            {SPACE_APPS
                .into_iter()
                .map(|app| {
                    let heading = format!("{} · {}", app.title, app.words.spaces);
                    view! { <SpaceOverview app token heading refresh /> }
                })
                .collect_view()}
        </main>
    }
}

#[component]
fn Home() -> impl IntoView {
    view! {
        <main class="screen">
            <nav class="apps" aria-label="Applikationen">
                {APPS
                    .iter()
                    .map(|app| {
                        view! {
                            <a class="app" href=app.href>
                                <img class="app-icon" src=app.icon alt="" width="96" height="96" />
                                <span class="app-name">{app.name}</span>
                                <span class="app-hint">{app.hint}</span>
                            </a>
                        }
                    })
                    .collect_view()}
            </nav>
            <details class="install">
                <summary>{INSTALL_TITLE}</summary>
                <div class="install__guides">
                    {INSTALL
                        .iter()
                        .map(|guide| {
                            view! {
                                <section>
                                    <h2>{guide.platform}</h2>
                                    <ol>{guide.steps.iter().map(|step| view! { <li>{*step}</li> }).collect_view()}</ol>
                                </section>
                            }
                        })
                        .collect_view()}
                </div>
                <p class="install__note">{INSTALL_NOTE}</p>
            </details>
            <footer class="dock">
                <p>{FOOTER}</p>
            </footer>
        </main>
    }
}
