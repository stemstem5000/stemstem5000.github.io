//! Everything for one budget file: overview, inputs and versions.

use budget_core::describe_path;
use budget_core::storage::{Revision, latest_revision};
use leptos::prelude::*;
use spaces_core::lang::tr;
use spaces_core::trf;
use spaces_web::components::app_menu::AppMenu;
use spaces_web::components::info::Info;
use spaces_web::components::start::AccountLink;
use spaces_web::history::{History, history_buttons, keep_mine};
use spaces_web::tabs::{slide_marker, tab_face};

use super::budget_form::BudgetForm;
use super::charts::BudgetChart;
use super::overview::{BudgetStatus, CategoryTable, ChecksPanel, Period, PeriodSwitch, load_period};
use crate::browser::{confirm, format_date_time};
use crate::draft::BudgetDraft;
use crate::editor::{Editor, SaveProblem, Session};
use crate::working_copy::clear_working_copy;

#[derive(Clone, Copy, PartialEq, Eq)]
enum Tab {
    Overview,
    Inputs,
    Revisions,
}

fn tabs() -> [(Tab, &'static str); 3] {
    [
        (Tab::Overview, tr("Übersicht", "Overview")),
        (Tab::Inputs, tr("Plan", "Plan")),
        (Tab::Revisions, tr("Versionen", "Versions")),
    ]
}

fn file_status(editor: Editor) -> String {
    let name = editor.file_name.get();
    if !editor.saved_to_file.get() {
        tr("nicht in Datei gespeichert", "not saved to a file").to_owned()
    } else if editor.overwrites_in_place.get() {
        trf!("gespeichert in «{name}»", "saved in “{name}”")
    } else {
        trf!("gespeichert als «{name}»", "saved as “{name}”")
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
                            {tr("«", "“")} {editor.file_name.get_untracked()} {tr("» wurde inzwischen anderswo geändert (Version ", "” was changed elsewhere in the meantime (version ")}
                            {latest.version} {tr(" vom ", " of ")} {format_date_time(&latest.saved_at)} {tr("). Deine Version wurde nicht geschrieben.", "). Your version was not written.")}
                        </p>
                        <div class="button-row">
                            <button type="button" class="button" on:click=move |_| editor.reload_from_disk(on_disk.clone())>
                                {tr("Datei laden (eigene Änderungen verwerfen)", "Load file (discard own changes)")}
                            </button>
                            <button type="button" class="button button--ghost" on:click=move |_| editor.overwrite_disk()>
                                {tr("Trotzdem überschreiben", "Overwrite anyway")}
                            </button>
                        </div>
                    </div>
                }
                .into_any()
            }
            other => {
                let message = match other {
                    SaveProblem::Error(message) => {
                        trf!("Speichern fehlgeschlagen: {message}", "Saving failed: {message}")
                    }
                    _ => tr(
                        "Speichern abgebrochen – die Version ist angelegt, aber noch nicht in einer Datei.",
                        "Saving cancelled – the version exists, but not in a file yet.",
                    )
                    .to_owned(),
                };
                view! {
                    <div class="banner banner--error" role="alert">
                        <p>{message}</p>
                        <button type="button" class="button" on:click=move |_| editor.save_again()>{tr("Erneut speichern", "Save again")}</button>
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
    let dirty = move || editor.is_dirty.get();
    // A new budget, or one whose last save was cancelled, is written without changes.
    let write_only = move || !dirty() && !editor.saved_to_file.get() && editor.problem.with(Option::is_none);
    let save = move |_| {
        editor.save(&note.get_untracked());
        note.set(String::new());
    };
    let discard = move |_| {
        editor.discard();
        note.set(String::new());
    };

    view! {
        <div class="savebar">
            <span class="savebar__status">
                {move || if !is_valid() {
                    tr("Eingaben ungültig", "Invalid input").to_owned()
                } else if dirty() {
                    tr("Ungespeicherte Änderungen", "Unsaved changes").to_owned()
                } else {
                    format!("Version {} · {}", editor.latest.with(|l| l.version), file_status(editor))
                }}
            </span>
            // Only with something to save, so the bar stays small the rest of the time.
            <Show when=dirty>
                <input class="savebar__note" placeholder=tr("Notiz zur Änderung (optional)", "Note about the change (optional)") maxlength="200"
                    prop:value=move || note.get()
                    on:input=move |ev| note.set(event_target_value(&ev)) />
                <button type="button" class="button button--ghost" disabled=move || editor.busy.get() on:click=discard>
                    {tr("Verwerfen", "Discard")}
                </button>
            </Show>
            {move || if write_only() {
                view! {
                    <button type="button" class="button button--primary" disabled=move || editor.busy.get()
                        on:click=move |_| editor.save_again()>
                        {tr("In Datei speichern", "Save to file")}
                    </button>
                }.into_any()
            } else {
                view! {
                    <button type="button" class="button button--primary"
                        disabled=move || !dirty() || !is_valid() || editor.busy.get() on:click=save>
                        {tr("Speichern", "Save")}
                    </button>
                }.into_any()
            }}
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
                    view! { <span class="tag">{tr("aktuell", "current")}</span> }.into_any()
                } else {
                    view! {
                        <button type="button" class="button button--ghost" disabled=disabled on:click=move |_| editor.restore(version)>
                            {tr("Wiederherstellen", "Restore")}
                        </button>
                    }
                    .into_any()
                }}
            </li>
        }
    };
    view! {
        <section class="card">
            <h2>
                {tr("Versionen", "Versions")}
                <Info about=tr("Versionen", "Versions")>
                    {tr("Jede Speicherung wird als neue Version in der Datei abgelegt – nichts wird überschrieben. ", "Every save is stored in the file as a new version – nothing is overwritten. ")}
                    {tr("Wiederherstellen legt den alten Stand als neue Version an.", "Restoring creates the old state as a new version.")}
                </Info>
            </h2>
            <button type="button" class="button" on:click=move |_| editor.download_copy()>{tr("Kopie der Datei herunterladen", "Download a copy of the file")}</button>
            <ol class="revisions">
                {move || editor.document.with(|d| d.revisions.iter().rev().cloned().map(row).collect_view())}
            </ol>
        </section>
    }
}

/// The problems in the inputs, each with its place in the words of the form.
fn described_issues(inputs: BudgetDraft) -> Signal<Vec<(String, String)>> {
    Signal::derive(move || {
        inputs.issues.with(|issues| {
            inputs.draft.with(|b| issues.iter().map(|i| (describe_path(b, &i.path), i.message.clone())).collect())
        })
    })
}

/// Figures, chart, categories and checks of the budget, for a month or a year.
pub fn overview_tab(inputs: BudgetDraft) -> impl IntoView {
    let period = RwSignal::new(load_period());
    let figures = Signal::derive(move || {
        inputs.evaluation.with(|e| if period.get() == Period::Year { e.yearly.clone() } else { e.monthly.clone() })
    });
    let summary = Signal::derive(move || figures.with(|f| f.summary.clone()));
    let reserved = Signal::derive(move || inputs.evaluation.with(|e| e.reserved.clone()));
    let checks = Signal::derive(move || inputs.evaluation.with(|e| e.checks.clone()));
    let issues = described_issues(inputs);
    view! {
        <PeriodSwitch period />
        <ChecksPanel checks issues />
        <BudgetStatus summary period reserved />
        <BudgetChart figures period />
        <CategoryTable summary period />
    }
}

/// The inputs, with whether the budget fits beside them.
pub fn inputs_tab(inputs: BudgetDraft) -> impl IntoView {
    let summary = Signal::derive(move || inputs.evaluation.with(|e| e.monthly.summary.clone()));
    let reserved = Signal::derive(move || inputs.evaluation.with(|e| e.reserved.clone()));
    let checks = Signal::derive(move || inputs.evaluation.with(|e| e.checks.clone()));
    let issues = described_issues(inputs);
    view! {
        <div class="grid-2 grid-2--inputs">
            <BudgetForm editor=inputs />
            <div class="stack sticky-side">
                <BudgetStatus summary reserved compact=true />
                <ChecksPanel checks issues />
            </div>
        </div>
    }
}

#[component]
pub fn DocumentWorkspace(session: Session, #[prop(into)] on_close: Callback<()>) -> impl IntoView {
    // A brand-new, still empty budget starts with the inputs; everything else with the overview.
    let is_empty_new = !session.saved_to_file
        && session.document.revisions.len() == 1
        && session.draft.as_ref().unwrap_or(&latest_revision(&session.document).budget).incomes.is_empty();
    let editor = Editor::new(session);
    let history = History::new(editor.draft, keep_mine);
    let tab = RwSignal::new(if is_empty_new { Tab::Inputs } else { Tab::Overview });

    let close = move |()| {
        let message = tr(
            "Es gibt Änderungen, die noch nicht in der Datei gespeichert sind. Trotzdem schliessen? \
                       Sie bleiben als Zwischenstand in diesem Browser erhalten.",
            "There are changes that are not saved to the file yet. Close anyway? They stay in this browser as a working copy.",
        );
        if !editor.has_unsaved_work.get_untracked() {
            clear_working_copy(); // everything is in the file; nothing to resume
            on_close.run(());
        } else if confirm(message) {
            on_close.run(()); // the working copy keeps the unsaved changes
        }
    };

    let has_issues = move || editor.issues.with(|i| !i.is_empty());
    // The marker slides to the chosen tab; a new tab fades in.
    let tab_row = NodeRef::<leptos::html::Nav>::new();
    slide_marker(move || tab_row.get().map(Into::into), move || tab.track());
    let content = move || match tab.get() {
        Tab::Overview => overview_tab(editor.inputs).into_any(),
        Tab::Inputs => inputs_tab(editor.inputs).into_any(),
        Tab::Revisions => view! { <RevisionList editor /> }.into_any(),
    };

    view! {
        <main class="app">
            <header class="header">
                <div class="header__title">
                    <AppMenu title=Signal::derive(move || editor.document.with(|d| d.name.clone())) on_start=close start_label=tr("Schliessen, zur Startseite", "Close, to the start page") spaces=false />
                    <span class="header__status">{history_buttons(history)} <AccountLink /></span>
                </div>
                <nav class="tabs" role="tablist" node_ref=tab_row>
                    {tabs().into_iter().map(|(id, label)| view! {
                        <button type="button" role="tab" aria-selected=move || (tab.get() == id).to_string()
                            class="tab" class:tab--active=move || tab.get() == id on:click=move |_| tab.set(id)>
                            {tab_face(label)}
                        </button>
                    }).collect_view()}
                </nav>
            </header>
            <SaveBar editor />
            <Show when=has_issues>
                <p class="banner" role="status">{tr("Eingaben ungültig – angezeigt werden die Zahlen des letzten gültigen Stands.", "Invalid input – the numbers shown are from the last valid state.")}</p>
            </Show>
            {move || view! { <div class="tab-panel">{content()}</div> }}
        </main>
    }
}
