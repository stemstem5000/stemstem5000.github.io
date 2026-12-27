//! Everything both storage modes share: header with tabs, the list of invalid
//! inputs and the recipes. The mode adds its status bar and the content of the
//! tab «Versionen» of a file. No plan: baking is not every day.

use spaces_core::lang::tr;
use spaces_core::trf;
use std::time::Duration;

use backen_core::storage::document::export_book;
use backen_core::{RecipeBook, ValidationIssue};
use leptos::prelude::*;
use leptos::task::spawn_local;
use spaces_web::components::app_menu::AppMenu;
use spaces_web::components::start::AccountLink;
use spaces_web::tabs::{slide_marker, tab_face};

use super::recipe_list::RecipeList;
use crate::book_ctx::BookCtx;
use crate::browser::{local_today, now_iso, scroll_to_top};
use recipe_web::photos::{PhotoContext, PhotoSource, collect_photos};
use spaces_web::file_access::download;

#[derive(Clone, Copy, PartialEq, Eq)]
enum Tab {
    Recipes,
    Versions,
}

fn tabs() -> [(Tab, &'static str); 1] {
    [(Tab::Recipes, tr("Rezepte", "Recipes"))]
}

/// Turns «recipes.3.name» into «Rezepte › Zopf › Name» so issues can be found.
fn describe_issue(book: &RecipeBook, issue: &ValidationIssue) -> String {
    let mut parts = issue.path.split('.');
    let (section, index, field) = (parts.next(), parts.next(), parts.next());
    match section {
        Some("recipes") => {
            let position: usize = index.and_then(|i| i.parse().ok()).unwrap_or(0);
            let name = book
                .recipes
                .get(position)
                .map(|r| r.name.clone())
                .filter(|n| !n.trim().is_empty())
                .unwrap_or_else(|| trf!("Rezept {}", "Recipe {}", position + 1));
            let field =
                field.map(|f| format!(" › {}", if f == "name" { tr("Name", "Name") } else { f })).unwrap_or_default();
            trf!("Rezepte › {name}{field}: {}", "Recipes › {name}{field}: {}", issue.message)
        }
        _ => issue.message.clone(),
    }
}

/// The file name for a book's name, without characters file systems refuse.
fn safe_file_name(name: &str) -> String {
    let cleaned: String = name.chars().map(|c| if r#"\/:*?"<>|"#.contains(c) { '-' } else { c }).collect();
    format!("{cleaned}.json")
}

/// Downloads a readable copy of the book with its photos, e.g. as a backup or to move it to the other mode.
pub fn download_book_copy(name: String, book: RecipeBook, source: PhotoSource) {
    spawn_local(async move {
        let ids: Vec<String> = book.recipes.iter().flat_map(|r| r.photo_ids()).cloned().collect();
        let photos = collect_photos(&source, &ids).await;
        let _ = download(&safe_file_name(&name), &export_book(&name, &book, &photos, &now_iso()));
    });
}

/// Today, updated when the date changes while the page is open.
pub fn today_signal() -> RwSignal<String> {
    let today = RwSignal::new(local_today());
    let update = move || {
        let now = local_today();
        if today.with_untracked(|t| *t != now) {
            today.set(now);
        }
    };
    if let Ok(handle) = set_interval_with_handle(update, Duration::from_secs(60)) {
        on_cleanup(move || handle.clear());
    }
    let listener = window_event_listener_untyped("visibilitychange", move |_| update());
    on_cleanup(move || listener.remove());
    today
}

#[component]
pub fn BookEditor(
    #[prop(into)] title: Signal<String>,
    /// Small label next to the title, e.g. «Datei».
    mode_label: &'static str,
    /// Shows the menu to switch between books instead of the title.
    #[prop(optional)]
    switcher: bool,
    ctx: BookCtx,
    /// Where this mode keeps the photos.
    photos: PhotoSource,
    /// What is invalid and when it is saved.
    invalid_note: &'static str,
    /// Back to the start page.
    #[prop(into)]
    on_close: Callback<()>,
    /// Messages of the mode under the header: saving, conflicts, notices.
    #[prop(into)]
    bar: ViewFn,
    /// Small save indicator at the right of the header (online mode).
    #[prop(optional, into)]
    status: Option<ViewFn>,
    /// Content of the tab «Versionen» (with a file; online spaces have settings instead).
    #[prop(optional, into)]
    versions: Option<ViewFn>,
) -> impl IntoView {
    provide_context(ctx);
    provide_context::<PhotoContext>(StoredValue::new_local(photos));
    let tab = RwSignal::new(Tab::Recipes);
    let tabs: Vec<_> =
        tabs().into_iter().chain(versions.is_some().then_some((Tab::Versions, tr("Versionen", "Versions")))).collect();
    let issues = move || ctx.issues();

    // The marker slides to the chosen tab; a new tab fades in.
    let tab_row = NodeRef::<leptos::html::Nav>::new();
    slide_marker(move || tab_row.get().map(Into::into), move || tab.track());
    let content = move || match tab.get() {
        Tab::Recipes => view! { <RecipeList /> }.into_any(),
        Tab::Versions => view! { <div class="stack">{versions.as_ref().map(ViewFn::run)}</div> }.into_any(),
    };

    view! {
        <main class="app">
            <header class="header">
                <div class="header__title">
                    {if switcher {
                        view! { <AppMenu on_start=on_close /> }.into_any()
                    } else {
                        view! { <AppMenu title on_start=on_close start_label=tr("Schliessen, zur Startseite", "Close, to the start page") spaces=false /> }.into_any()
                    }}
                    {match status {
                        Some(status) => view! { <span class="header__status">{status.run()}</span> }.into_any(),
                        None => view! { <span class="tag">{mode_label}</span> <span class="header__status"><AccountLink /></span> }.into_any(),
                    }}
                </div>
                // A single tab says nothing.
                {(tabs.len() > 1).then(|| view! {
                    <nav class="tabs" role="tablist" node_ref=tab_row>
                        {tabs.into_iter().map(|(id, label)| view! {
                            <button type="button" role="tab" aria-selected=move || (tab.get() == id).to_string()
                                class="tab" class:tab--active=move || tab.get() == id on:click=move |_| { tab.set(id); scroll_to_top(); }>
                                {tab_face(label)}
                            </button>
                        }).collect_view()}
                    </nav>
                })}
            </header>
            {bar.run()}
            {move || {
                let issues = issues();
                (!issues.is_empty()).then(|| {
                    let items = ctx.book.with(|book| {
                        issues.iter().take(5).map(|issue| view! { <li>{describe_issue(book, issue)}</li> }).collect_view()
                    });
                    view! {
                        <div class="banner" role="status">
                            <p>{invalid_note}</p>
                            <ul class="issues">{items}</ul>
                        </div>
                    }
                })
            }}
            {move || view! { <div class="tab-panel">{content()}</div> }}
        </main>
    }
}
