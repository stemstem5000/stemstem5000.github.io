//! The admin area (#admin): hand out access. A person gets a token for the
//! data repository as an access link; with it, they create their own spaces
//! in every app and invite others. Nothing entered here is stored.

use leptos::prelude::*;
use leptos::task::spawn_local;
use spaces_core::links::{SpaceRequest, access_link};
use wasm_bindgen::JsCast;

use crate::browser::{app_url, can_share, copy_to_clipboard, share};
use crate::config::app;

fn select_on_focus(ev: leptos::ev::FocusEvent) {
    if let Some(t) = ev.target().and_then(|t| t.dyn_into::<web_sys::HtmlTextAreaElement>().ok()) {
        t.select();
    }
}

#[component]
fn CopyField(label: &'static str, #[prop(into)] value: Signal<String>) -> impl IntoView {
    let copied = RwSignal::new(false);
    let copy = move |_| {
        let text = value.get_untracked();
        spawn_local(async move {
            if copy_to_clipboard(&text).await {
                copied.try_set(true);
            }
        });
    };
    let send = move |_| {
        let url = value.get_untracked();
        spawn_local(async move {
            let _ = share(&format!("Zugang zu {}", app().title), None, &url).await;
        });
    };
    view! {
        <label class="field">
            <span class="field__label">{label}</span>
            <textarea class="invite-link" readonly rows="3" prop:value=move || value.get() on:focus=select_on_focus></textarea>
        </label>
        <div class="button-row">
            <button type="button" class="button copy-button" on:click=copy>
                {move || if copied.get() { "Kopiert ✓" } else { "Kopieren" }}
            </button>
            {can_share().then(|| view! { <button type="button" class="button button--ghost" on:click=send>"Teilen …"</button> })}
        </div>
    }
}

#[component]
pub fn AdminView(
    /// A request for access, opened from its link.
    request: Option<SpaceRequest>,
    /// The request was answered or dismissed.
    #[prop(into)]
    on_request_done: Callback<()>,
    #[prop(into)] on_back: Callback<()>,
) -> impl IntoView {
    let token = RwSignal::new(String::new());
    let request = RwSignal::new(request);
    let link = Signal::derive(move || access_link(&token.get(), &app_url()));
    let has_token = move || !token.with(|t| t.trim().is_empty());
    let repo = format!("{}/{}", app().repo_owner, app().repo_name);
    let dismiss = move |_| {
        request.set(None);
        on_request_done.run(());
    };

    view! {
        <main class="app app--narrow">
            <header class="header">
                <div class="header__title">
                    <button type="button" class="button button--ghost" on:click=move |_| on_back.run(())>"← Zurück"</button>
                    <h1>"Admin"</h1>
                </div>
            </header>
            {move || request.get().map(|r| view! {
                <section class="card request-panel">
                    <h3>"Anfrage von «" {r.name} "»"</h3>
                    {(!r.message.is_empty()).then(|| view! { <p class="request-panel__message">{r.message}</p> })}
                    <p class="muted">"Erstelle unten einen Zugangslink und schick ihn der Person zurück."</p>
                    <button type="button" class="button button--ghost" on:click=dismiss>"Anfrage schliessen"</button>
                </section>
            })}
            <section class="card stack">
                <h2>"Zugang erteilen"</h2>
                <p class="muted">
                    "Ein Zugangslink gilt für alle Apps (Budget, Mahlzeitenplan, …). Damit legt die Person eigene "
                    "Bereiche an und lädt andere dazu ein. Lesen kann sie nur Bereiche, deren Passphrase sie kennt."
                </p>
                <ol class="steps">
                    <li>
                        <a href="https://github.com/settings/personal-access-tokens/new" target="_blank" rel="noopener noreferrer">
                            "Token auf GitHub erstellen"
                        </a>
                        ": Fine-grained, nur Repository " <code>{repo.clone()}</code>
                        ", Berechtigung «Contents: Read and write». Ein Token pro Person."
                    </li>
                    <li>"Token hier einfügen und den Link der Person schicken."</li>
                </ol>
                <label class="field">
                    <span class="field__label">"Token für " {repo}</span>
                    <input type="password" autocomplete="off" spellcheck="false"
                        placeholder=if cfg!(debug_assertions) { "Entwicklung: dev" } else { "github_pat_…" }
                        prop:value=move || token.get() on:input=move |ev| token.set(event_target_value(&ev)) />
                </label>
                <Show when=has_token>
                    <CopyField label="Zugangslink" value=link />
                    <p class="muted">
                        "Der Link enthält den Token: nur direkt an die Person schicken (z. B. Signal), nicht in Gruppen oder "
                        "öffentlich. Zugang entziehen: den Token auf GitHub löschen."
                    </p>
                </Show>
            </section>
        </main>
    }
}
