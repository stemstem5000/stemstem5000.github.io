//! About the apps (at `#info`): what each one does, how to install them, the
//! account and the data. The texts are in `hub_core`; each topic opens in a window.

use hub_core::APPS;
use hub_core::about::{Block, EXPIRY_HEADING, TOPICS, Topic};
use leptos::prelude::*;
use spaces_web::browser::now_iso;
use spaces_web::components::sheet::sheet;
use spaces_web::device::access_expiry;

pub const HASH: &str = "#info";

/// An i in a circle.
pub fn icon() -> impl IntoView {
    view! {
        <svg viewBox="0 0 24 24" width="22" height="22" aria-hidden="true" fill="none"
            stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round">
            <circle cx="12" cy="12" r="9" />
            <path d="M12 11v5.5M12 7.5v.01" />
        </svg>
    }
}

#[component]
pub fn InfoPage(#[prop(into)] on_back: Callback<()>) -> impl IntoView {
    view! {
        <main class="screen admin info">
            <header class="admin__header">
                <button type="button" class="button button--ghost" on:click=move |_| on_back.run(())>"← Zurück"</button>
                <h1>"Über die Apps"</h1>
            </header>
            <section class="card stack">
                <h2>"Was es gibt"</h2>
                <ul class="info__apps">
                    {APPS
                        .iter()
                        .map(|app| view! {
                            <li>
                                <img src=app.icon alt="" width="44" height="44" />
                                <div>
                                    <h3>{app.name}</h3>
                                    <p>{app.about}</p>
                                </div>
                            </li>
                        })
                        .collect_view()}
                </ul>
            </section>
            {TOPICS.iter().map(topic).collect_view()}
            <p class="info__licenses">
                <a href="./licenses.txt" target="_blank" rel="noopener">"Lizenzen"</a>
            </p>
        </main>
    }
}

fn topic(topic: &'static Topic) -> impl IntoView {
    let today: String = now_iso().chars().take(10).collect();
    let expires = access_expiry(&today).is_some();
    let open = RwSignal::new(false);
    view! {
        <button type="button" class="more__item info__topic" on:click=move |_| open.set(true)>
            <span class="more__text">
                <strong>{topic.title}</strong>
                <span>{topic.hint}</span>
            </span>
            {crate::chevron()}
        </button>
        {sheet(open, topic.title, move || {
            let blocks = topic.blocks.iter().filter(|b| expires || b.heading != EXPIRY_HEADING);
            view! { <div class="info info__blocks">{blocks.map(block).collect_view()}</div> }
        })}
    }
}

fn block(block: &'static Block) -> impl IntoView {
    view! {
        <section>
            <h3>{block.heading}</h3>
            {(!block.text.is_empty()).then(|| view! { <p>{block.text}</p> })}
            {(!block.steps.is_empty()).then(|| view! {
                <ol>{block.steps.iter().map(|step| view! { <li>{*step}</li> }).collect_view()}</ol>
            })}
        </section>
    }
}
