//! About the apps (at `#info`): what each one does, how to install them, the
//! account and the data. The texts are in `hub_core`; each topic opens in a window.

use hub_core::about::{Block, Topic, expiry_heading, topics};
use hub_core::apps;
use leptos::prelude::*;
use spaces_core::lang::tr;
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
                <button type="button" class="button button--ghost" on:click=move |_| on_back.run(())>{tr("← Zurück", "← Back")}</button>
                <h1>{tr("Über die Apps", "About the apps")}</h1>
            </header>
            <section class="card stack">
                <h2>{tr("Was es gibt", "What there is")}</h2>
                <ul class="info__apps">
                    {apps()
                        .into_iter()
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
            {topics().into_iter().map(topic).collect_view()}
            <p class="info__licenses">
                <a href="./licenses.txt" target="_blank" rel="noopener">{tr("Lizenzen", "Licences")}</a>
            </p>
        </main>
    }
}

fn topic(topic: Topic) -> impl IntoView {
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
            let blocks = topic.blocks.iter().filter(|b| expires || b.heading != expiry_heading());
            view! { <div class="info info__blocks">{blocks.map(block).collect::<Vec<_>>()}</div> }
        })}
    }
}

fn block(block: &Block) -> impl IntoView + use<> {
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
