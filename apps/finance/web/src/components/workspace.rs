//! Everything for one client's file: overview, inputs, projection, returns and versions.

use finanzapp_core::storage::{Revision, latest_revision};
use finanzapp_core::year_is_over;
use leptos::prelude::*;

use super::close_year::CloseYearDialog;
use super::overview::{
    AssetSummaryTable, ChecksPanel, KpiTiles, PensionBadge, PensionStatus, ProjectionTable, ReturnsView,
};
use super::plan_form::PlanForm;
use super::wealth_chart::WealthChart;
use crate::browser::{confirm, format_date_time, today};
use crate::draft::PlanDraft;
use crate::editor::{Editor, SaveProblem, Session};
use crate::working_copy::clear_working_copy;

/// The views of a plan, the same for a file and an online plan.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum PlanView {
    Overview,
    Inputs,
    Projection,
    Returns,
}

pub const PLAN_TABS: [(PlanView, &str); 4] = [
    (PlanView::Overview, "Übersicht"),
    (PlanView::Inputs, "Eingaben"),
    (PlanView::Projection, "Projektion"),
    (PlanView::Returns, "Rendite"),
];

#[derive(Clone, Copy, PartialEq, Eq)]
enum Tab {
    Plan(PlanView),
    Revisions,
}

/// Overview, inputs, projection or returns of the plan being edited.
pub fn plan_view(plan: PlanDraft, view: PlanView) -> AnyView {
    let summary = Signal::derive(move || plan.evaluated.with(|(_, e)| e.summary.clone()));
    let checks = Signal::derive(move || plan.evaluated.with(|(_, e)| e.checks.clone()));
    let projection = Signal::derive(move || plan.evaluated.with(|(_, e)| e.projection.clone()));
    let assets = Signal::derive(move || plan.evaluated.with(|(p, _)| p.assets.clone()));
    let retirement_year = move || plan.evaluated.with(|(p, _)| p.assumptions.retirement_year());
    let target_rate = move || plan.evaluated.with(|(p, _)| p.assumptions.target_replacement_rate);
    let issues: Signal<_> = plan.issues.into();
    let year_over =
        Signal::derive(move || plan.draft.with(|p| year_is_over(p, today()).then(|| p.assumptions.current_year())));
    let on_close_year = Callback::new(move |()| plan.closing_year.set(true));
    match view {
        PlanView::Overview => view! {
            <CloseYearDialog plan />
            <ChecksPanel checks issues year_over on_close_year />
            {move || view! {
                <PensionStatus summary=summary.get() retirement_year=retirement_year() target_replacement_rate=target_rate() />
            }}
            {move || view! { <KpiTiles summary=summary.get() retirement_year=retirement_year() /> }}
            <WealthChart projection assets />
            {move || view! { <AssetSummaryTable summary=summary.get() retirement_year=retirement_year() assets=assets.get() /> }}
        }
        .into_any(),
        PlanView::Inputs => view! {
            <CloseYearDialog plan />
            <PensionBadge summary />
            <ChecksPanel checks issues year_over on_close_year />
            <PlanForm editor=plan />
        }
        .into_any(),
        PlanView::Projection => {
            (move || view! { <ProjectionTable projection=projection.get() assets=assets.get() /> }).into_any()
        }
        PlanView::Returns => {
            (move || plan.evaluated.with(|(_, e)| view! { <ReturnsView performance=e.performance.clone() /> }))
                .into_any()
        }
    }
}

fn file_status(editor: Editor) -> String {
    let name = editor.file_name.get();
    if !editor.saved_to_file.get() {
        "nicht in Datei gespeichert".to_owned()
    } else if editor.overwrites_in_place.get() {
        format!("gespeichert in «{name}»")
    } else {
        format!("gespeichert als «{name}»")
    }
}

#[component]
fn ProblemBanner(editor: Editor) -> impl IntoView {
    move || {
        let problem = editor.problem.get()?;
        let view = match problem {
            SaveProblem::Conflict(on_disk) => {
                let latest = latest_revision(&on_disk).clone();
                let on_disk = *on_disk;
                view! {
                    <div class="banner banner--error" role="alert">
                        <p>
                            "«" {editor.file_name.get_untracked()} "» wurde inzwischen anderswo geändert (Version "
                            {latest.version} " vom " {format_date_time(&latest.saved_at)} "). Deine Version wurde nicht geschrieben."
                        </p>
                        <div class="button-row">
                            <button type="button" class="button" on:click=move |_| editor.reload_from_disk(on_disk.clone())>
                                "Datei laden (eigene Änderungen verwerfen)"
                            </button>
                            <button type="button" class="button button--ghost" on:click=move |_| editor.overwrite_disk()>
                                "Trotzdem überschreiben"
                            </button>
                        </div>
                    </div>
                }
                .into_any()
            }
            other => {
                let message = match other {
                    SaveProblem::Error(message) => format!("Speichern fehlgeschlagen: {message}"),
                    _ => "Speichern abgebrochen – die Version ist angelegt, aber noch nicht in einer Datei.".to_owned(),
                };
                view! {
                    <div class="banner banner--error" role="alert">
                        <p>{message}</p>
                        <button type="button" class="button" on:click=move |_| editor.save_again()>"Erneut speichern"</button>
                    </div>
                }
                .into_any()
            }
        };
        Some(view)
    }
}

#[component]
fn SaveBar(editor: Editor) -> impl IntoView {
    let note = RwSignal::new(String::new());
    let is_valid = move || editor.validation.with(Result::is_ok);
    // A new or not yet written document can be saved without changes, too.
    let can_save = move || if editor.is_dirty.get() { is_valid() } else { !editor.saved_to_file.get() };
    let save = move |_| {
        if editor.is_dirty.get_untracked() {
            editor.save(&note.get_untracked());
        } else {
            editor.save_again();
        }
        note.set(String::new());
    };
    let discard = move |_| {
        editor.discard();
        note.set(String::new());
    };

    view! {
        <div class="savebar">
            <span class="savebar__status">
                "Version " {move || editor.latest.with(|l| l.version)} " · " {move || file_status(editor)}
                {move || editor.is_dirty.get().then_some(" · ungespeicherte Änderungen")}
                {move || (!is_valid()).then_some(" · Eingaben ungültig")}
            </span>
            <input class="savebar__note" placeholder="Notiz zur Änderung (optional)" maxlength="200"
                prop:value=move || note.get()
                on:input=move |ev| note.set(event_target_value(&ev))
                disabled=move || !editor.is_dirty.get() />
            <button type="button" class="button button--ghost" disabled=move || !editor.is_dirty.get() || editor.busy.get()
                on:click=discard>
                "Verwerfen"
            </button>
            <button type="button" class="button button--primary" disabled=move || !can_save() || editor.busy.get() on:click=save>
                "Speichern"
            </button>
        </div>
        <ProblemBanner editor />
    }
}

#[component]
fn RevisionList(editor: Editor) -> impl IntoView {
    let disabled = move || editor.busy.get() || editor.is_dirty.get();
    let row = move |r: Revision| {
        let current = editor.latest.with_untracked(|l| l.version) == r.version;
        let version = r.version;
        view! {
            <li class="revision">
                <span class="revision__version">"v" {r.version}</span>
                <span class="revision__meta">
                    {format_date_time(&r.saved_at)}
                    {(!r.note.is_empty()).then(|| view! { <span class="muted">" · " {r.note.clone()}</span> })}
                </span>
                {if current {
                    view! { <span class="tag">"aktuell"</span> }.into_any()
                } else {
                    view! {
                        <button type="button" class="button button--ghost" disabled=disabled on:click=move |_| editor.restore(version)>
                            "Wiederherstellen"
                        </button>
                    }
                    .into_any()
                }}
            </li>
        }
    };
    view! {
        <section class="card">
            <h2>"Versionen"</h2>
            <p class="muted">
                "Jede Speicherung wird als neue Version in der Datei abgelegt – nichts wird überschrieben. "
                "Wiederherstellen legt den alten Stand als neue Version an."
            </p>
            <button type="button" class="button" on:click=move |_| editor.download_copy()>"Kopie der Datei herunterladen"</button>
            <ol class="revisions">
                {move || editor.document.with(|d| d.revisions.iter().rev().cloned().map(row).collect_view())}
            </ol>
        </section>
    }
}

#[component]
pub fn DocumentWorkspace(session: Session, #[prop(into)] on_close: Callback<()>) -> impl IntoView {
    let editor = Editor::new(session);
    let tab = RwSignal::new(Tab::Plan(PlanView::Overview));

    let close = move |_| {
        let message = "Es gibt Änderungen, die noch nicht in der Datei gespeichert sind. Trotzdem schliessen? \
                       Sie bleiben als Zwischenstand in diesem Browser erhalten.";
        if !editor.has_unsaved_work.get_untracked() {
            clear_working_copy(); // everything is in the file; nothing to resume
            on_close.run(());
        } else if confirm(message) {
            on_close.run(()); // the working copy keeps the unsaved changes
        }
    };

    let has_issues = move || editor.issues.with(|i| !i.is_empty());
    let plan = editor.plan_draft();
    let content = move || match tab.get() {
        Tab::Revisions => view! { <RevisionList editor /> }.into_any(),
        Tab::Plan(view) => plan_view(plan, view),
    };

    view! {
        <main class="app">
            <header class="header">
                <div class="header__title">
                    <button type="button" class="button button--ghost" on:click=close>"← Schliessen"</button>
                    <h1>{move || editor.document.with(|d| d.name.clone())}</h1>
                </div>
                <nav class="tabs" role="tablist">
                    {PLAN_TABS.into_iter().map(|(v, label)| (Tab::Plan(v), label))
                        .chain([(Tab::Revisions, "Versionen")])
                        .map(|(id, label)| view! {
                        <button type="button" role="tab" aria-selected=move || (tab.get() == id).to_string()
                            class="tab" class:tab--active=move || tab.get() == id on:click=move |_| tab.set(id)>
                            {label}
                        </button>
                    }).collect_view()}
                </nav>
            </header>
            <SaveBar editor />
            <Show when=has_issues>
                <p class="banner" role="status">"Eingaben ungültig – angezeigt werden die Zahlen des letzten gültigen Stands."</p>
            </Show>
            {content}
        </main>
    }
}
