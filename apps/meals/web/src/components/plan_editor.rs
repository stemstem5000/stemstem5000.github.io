//! Everything both storage modes share: header with tabs, the list of invalid
//! inputs and the tabs for plan, meals and settings. The mode adds its status
//! bar and the content of the tab «Versionen» of a file.

use spaces_core::lang::tr;
use spaces_core::trf;
use std::time::Duration;

use leptos::prelude::*;
use leptos::task::spawn_local;
use mahlzeiten_core::storage::plan_document::export_plan;
use mahlzeiten_core::{MealPlan, ValidationIssue};
use spaces_web::components::start::AccountLink;
use spaces_web::tabs::{slide_marker, tab_face};

use super::meal_list::MealList;
use super::plan_view::PlanView;
use super::settings_form::SettingsForm;
use crate::browser::{local_today, now_iso, scroll_to_top};
use crate::plan_ctx::PlanCtx;
use recipe_web::photos::{PhotoContext, PhotoSource, collect_photos};
use spaces_web::components::app_menu::AppMenu;
use spaces_web::file_access::download;

#[derive(Clone, Copy, PartialEq, Eq)]
enum Tab {
    Meals,
    Plan,
    Settings,
    Versions,
}

fn tabs() -> [(Tab, &'static str); 3] {
    [
        (Tab::Meals, tr("Gerichte", "Dishes")),
        (Tab::Plan, tr("Plan", "Plan")),
        (Tab::Settings, tr("Vorgaben", "Preferences")),
    ]
}

/// Turns «meals.3.name» into «Gerichte › Lasagne › Name» so issues can be found.
fn describe_issue(plan: &MealPlan, issue: &ValidationIssue) -> String {
    let mut parts = issue.path.split('.');
    let (section, index, field) = (parts.next(), parts.next(), parts.next());
    match section {
        Some("meals") => {
            let position: usize = index.and_then(|i| i.parse().ok()).unwrap_or(0);
            let name = plan
                .meals
                .get(position)
                .map(|m| m.name.clone())
                .filter(|n| !n.is_empty())
                .unwrap_or_else(|| trf!("Gericht {}", "Dish {}", position + 1));
            let field =
                field.map(|f| format!(" › {}", if f == "name" { tr("Name", "Name") } else { f })).unwrap_or_default();
            trf!("Gerichte › {name}{field}: {}", "Dishes › {name}{field}: {}", issue.message)
        }
        Some("settings") => trf!("Vorgaben: {}", "Preferences: {}", issue.message),
        Some("entries") => trf!("Plan: {}", "Plan: {}", issue.message),
        _ => issue.message.clone(),
    }
}

/// The file name for a plan's name, without characters file systems refuse.
fn safe_file_name(name: &str) -> String {
    let cleaned: String = name.chars().map(|c| if r#"\/:*?"<>|"#.contains(c) { '-' } else { c }).collect();
    format!("{cleaned}.json")
}

/// Downloads a readable copy of the plan with its photos, e.g. as a backup or to move it to the other mode.
pub fn download_plan_copy(name: String, plan: MealPlan, source: PhotoSource) {
    spawn_local(async move {
        let ids: Vec<String> = plan.meals.iter().flat_map(|m| m.photo_ids()).cloned().collect();
        let photos = collect_photos(&source, &ids).await;
        let _ = download(&safe_file_name(&name), &export_plan(&name, &plan, &photos, &now_iso()));
    });
}

/// Today, updated when the date changes while the page is open (e.g. on a phone left open overnight).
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
pub fn PlanEditor(
    #[prop(into)] title: Signal<String>,
    /// Small label next to the title, e.g. «Lokal» or «Gemeinsam».
    mode_label: &'static str,
    /// Shows the menu to switch between households instead of the title.
    #[prop(optional)]
    switcher: bool,
    ctx: PlanCtx,
    /// Where this mode keeps the photos of the meals.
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
    let tab = RwSignal::new(Tab::Meals);
    // Set when the plan sends here to add dishes; used up by the next look at the list.
    let own_first = StoredValue::new(false);
    let go_to_meals = move || {
        own_first.set_value(true);
        tab.set(Tab::Meals);
    };
    let tabs: Vec<_> =
        tabs().into_iter().chain(versions.is_some().then_some((Tab::Versions, tr("Versionen", "Versions")))).collect();
    let issues = move || ctx.issues();

    // The marker slides to the chosen tab; a new tab fades in.
    let tab_row = NodeRef::<leptos::html::Nav>::new();
    slide_marker(move || tab_row.get().map(Into::into), move || tab.track());
    let content = move || match tab.get() {
        Tab::Plan => view! { <PlanView on_go_to_meals=go_to_meals /> }.into_any(),
        Tab::Meals => {
            let own_first = own_first.try_update_value(std::mem::take).unwrap_or_default();
            view! { <MealList own_first /> }.into_any()
        }
        Tab::Settings => view! { <SettingsForm /> }.into_any(),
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
                    // The save indicator says enough about the mode; without it, the label does.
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
                    let items = ctx.plan.with(|plan| {
                        issues.iter().take(5).map(|issue| view! { <li>{describe_issue(plan, issue)}</li> }).collect_view()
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
