//! What is new in the apps (at `#neuigkeiten`), from `hub_core::news`. The
//! device remembers how many entries it has shown, so the home screen can say
//! that there are new ones.

use hub_core::news::{News, app_names, count_with_older, news};
use leptos::prelude::*;
use spaces_core::dates::format_swiss_date;
use spaces_core::lang::tr;
use spaces_core::trf;
use spaces_web::browser::{load_setting, store_setting};

pub const HASH: &str = "#neuigkeiten";
const SEEN_KEY: &str = "hub:news-seen";

/// «3 neu»; only «Neu» on a device that has not opened the page yet.
pub fn unseen_badge() -> Option<impl IntoView> {
    let seen = load_setting(SEEN_KEY).and_then(|n| n.parse::<usize>().ok());
    let count = count_with_older(news().len());
    let text = match seen {
        None => tr("Neu", "New").to_owned(),
        Some(seen) if seen < count => trf!("{} neu", "{} new", count - seen),
        Some(_) => return None,
    };
    Some(view! { <span class="more__badge">{text}</span> })
}

/// A megaphone.
pub fn icon() -> impl IntoView {
    view! {
        <svg viewBox="0 0 24 24" width="22" height="22" aria-hidden="true" fill="none"
            stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round">
            <path d="M4 10v4a1 1 0 0 0 1 1h3l9 4V5L8 9H5a1 1 0 0 0-1 1z" />
            <path d="M8 15l1.2 5h2.3l-1-4M20.5 10v4" />
        </svg>
    }
}

#[component]
pub fn NewsPage(#[prop(into)] on_back: Callback<()>) -> impl IntoView {
    let news = news();
    store_setting(SEEN_KEY, &count_with_older(news.len()).to_string());
    view! {
        <main class="screen admin">
            <header class="admin__header">
                <button type="button" class="button button--ghost" on:click=move |_| on_back.run(())>{tr("← Zurück", "← Back")}</button>
                <h1>{tr("Neuigkeiten", "News")}</h1>
            </header>
            {news
                .chunk_by(|a, b| a.date == b.date)
                .map(|day| view! {
                    <section class="card stack">
                        <h2>{format_swiss_date(day[0].date)}</h2>
                        <ul class="news">{day.iter().map(entry).collect_view()}</ul>
                    </section>
                })
                .collect_view()}
            <section class="card stack">
                <p class="muted">{tr("Fehlt dir etwas, oder funktioniert etwas nicht wie erwartet?", "Do you miss something, or does something not work as expected?")}</p>
                <div><a class="button button--primary" href=crate::tickets::HASH>{tr("Feedback geben", "Give feedback")}</a></div>
            </section>
        </main>
    }
}

fn entry(news: &News) -> impl IntoView + use<> {
    view! {
        <li>
            <span class="badge">{app_names(news)}</span>
            <h3>{news.title}</h3>
            <p>{news.text}</p>
        </li>
    }
}
