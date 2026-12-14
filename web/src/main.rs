//! Home screen in the browser: a Leptos view of the apps in `hub-core`.

use hub_core::{APPS, FOOTER};
use leptos::prelude::*;

fn main() {
    console_error_panic_hook::set_once();
    mount_to_body(Home);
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
            <footer class="dock">
                <p>{FOOTER}</p>
            </footer>
        </main>
    }
}
