//! Everything both storage modes share: header with tabs, the list of invalid
//! inputs and the list. The mode adds its status bar and the content of the
//! tab «Versionen» of a file.

use einkaufen_core::storage::document::export_list;
use einkaufen_core::{ShoppingList, ValidationIssue};
use leptos::prelude::*;
use spaces_core::lang::tr;
use spaces_core::trf;
use spaces_web::components::app_menu::AppMenu;
use spaces_web::components::start::AccountLink;
use spaces_web::tabs::{slide_marker, tab_face};

use super::departments::Departments;
use super::list_view::ListView;
use crate::browser::{now_iso, scroll_to_top};
use crate::list_ctx::ListCtx;
use spaces_web::file_access::download;

#[derive(Clone, Copy, PartialEq, Eq)]
enum Tab {
    List,
    Departments,
    Versions,
}

fn tabs() -> [(Tab, &'static str); 2] {
    [(Tab::List, tr("Liste", "List")), (Tab::Departments, tr("Läden", "Shops"))]
}

/// Turns «departments.3.name» into «Läden › 4. Abteilung» so issues can be found.
fn describe_issue(issue: &ValidationIssue) -> String {
    let mut parts = issue.path.split('.');
    let (section, index) = (parts.next(), parts.next());
    let position: usize = index.and_then(|i| i.parse().ok()).unwrap_or(0);
    match section {
        Some("departments") => {
            trf!("Läden › {}. Abteilung: {}", "Shops › department {}: {}", position + 1, issue.message)
        }
        Some("shops") => trf!("Läden › {}. Laden: {}", "Shops › shop {}: {}", position + 1, issue.message),
        Some("items") => trf!("Liste › {}. Artikel: {}", "List › item {}: {}", position + 1, issue.message),
        _ => issue.message.clone(),
    }
}

/// The file name for a list's name, without characters file systems refuse.
fn safe_file_name(name: &str) -> String {
    let cleaned: String = name.chars().map(|c| if r#"\/:*?"<>|"#.contains(c) { '-' } else { c }).collect();
    format!("{cleaned}.json")
}

/// Downloads a readable copy of the list, e.g. as a backup or to move it to the other mode.
pub fn download_list_copy(name: &str, list: &ShoppingList) {
    let _ = download(&safe_file_name(name), &export_list(name, list, &now_iso()));
}

#[component]
pub fn ListEditor(
    #[prop(into)] title: Signal<String>,
    /// Small label next to the title, e.g. «Datei».
    mode_label: &'static str,
    /// Shows the menu to switch between lists instead of the title.
    #[prop(optional)]
    switcher: bool,
    ctx: ListCtx,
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
    let tab = RwSignal::new(Tab::List);
    let tabs: Vec<_> =
        tabs().into_iter().chain(versions.is_some().then_some((Tab::Versions, tr("Versionen", "Versions")))).collect();
    let issues = move || ctx.issues();

    // The marker slides to the chosen tab; a new tab fades in.
    let tab_row = NodeRef::<leptos::html::Nav>::new();
    slide_marker(move || tab_row.get().map(Into::into), move || tab.track());
    let content = move || match tab.get() {
        Tab::List => view! { <ListView /> }.into_any(),
        Tab::Departments => view! { <Departments /> }.into_any(),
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
                <nav class="tabs" role="tablist" node_ref=tab_row>
                    {tabs.into_iter().map(|(id, label)| view! {
                        <button type="button" role="tab" aria-selected=move || (tab.get() == id).to_string()
                            class="tab" class:tab--active=move || tab.get() == id on:click=move |_| { tab.set(id); scroll_to_top(); }>
                            {tab_face(label)}
                        </button>
                    }).collect_view()}
                </nav>
            </header>
            {bar.run()}
            {move || {
                let issues = issues();
                (!issues.is_empty()).then(|| {
                    let items =
                        issues.iter().take(5).map(|issue| view! { <li>{describe_issue(issue)}</li> }).collect_view();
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
