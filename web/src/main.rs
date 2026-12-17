//! Home screen in the browser: a Leptos view of the apps in `hub-core`.

use hub_core::{APPS, FOOTER, INSTALL, INSTALL_NOTE, INSTALL_TITLE};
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
