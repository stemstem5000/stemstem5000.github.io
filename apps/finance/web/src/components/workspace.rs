//! Everything for one client's file: overview, inputs, projection, returns and versions.

use finanzapp_core::storage::{Revision, latest_revision};
use finanzapp_core::wealth_tax::yearly_wealth_tax;
use finanzapp_core::{
    Course, Scenario, case_assets, case_summary, describe_path, emergency_fund_id, scenario_course, year_to_close,
    yearly_growth,
};
use leptos::prelude::*;
use spaces_core::lang::tr;
use spaces_core::trf;
use spaces_web::components::app_menu::AppMenu;
use spaces_web::components::start::AccountLink;
use spaces_web::history::{History, history_buttons, keep_mine};

use super::asset_cases::AssetCasesCard;
use super::cases::{CaseChoice, CaseStatus};
use super::close_year::CloseYearDialog;
use super::likelihood::{LikelihoodCard, SaferCard};
use super::overview::{
    AllFigures, AssetSummaryTable, AssetsCard, ChecksPanel, PensionBadge, ProjectionTable, ReturnsView, ShownIssue,
};
use super::plan_form::{HistoryCard, PlanForm};
use super::retirement::{DrawdownBadge, DrawdownTable, RetiredAssetsTable, RetirementNotice};
use super::scenarios::{BondsCard, EventsCard, FundCards};
use super::wealth_chart::WealthChart;
use super::yearly_charts::{GoalCard, GrowthCard, NeedCard, WealthTaxCard};
use crate::browser::{confirm, focus_field, format_date_time, today};
use crate::draft::PlanDraft;
use crate::editor::{Editor, SaveProblem, Session};
use crate::working_copy::clear_working_copy;
use spaces_web::tabs::{slide_marker, tab_face};

/// The views of a plan, the same for a file and an online plan.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum PlanView {
    Overview,
    Inputs,
    Projection,
    Risk,
    Returns,
}

pub fn plan_tabs() -> [(PlanView, &'static str); 5] {
    [
        (PlanView::Overview, tr("Übersicht", "Overview")),
        (PlanView::Projection, tr("Projektion", "Projection")),
        (PlanView::Risk, tr("Risiko", "Risk")),
        (PlanView::Inputs, tr("Plan", "Plan")),
        (PlanView::Returns, tr("Rendite", "Return")),
    ]
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Tab {
    Plan(PlanView),
    Revisions,
}

/// Overview, inputs, projection, risk or returns of the plan being edited.
pub fn plan_view(plan: PlanDraft, view: PlanView) -> AnyView {
    let summary = Signal::derive(move || plan.evaluated.with(|(_, e)| e.summary.clone()));
    let checks = Signal::derive(move || plan.evaluated.with(|(_, e)| e.checks.clone()));
    let projection = Signal::derive(move || plan.evaluated.with(|(_, e)| e.projection.clone()));
    // Some in retirement: the views then show how the wealth is used up.
    let drawdown = Signal::derive(move || plan.evaluated.with(|(_, e)| e.drawdown.clone()));
    let retirement_year = move || plan.evaluated.with(|(p, _)| p.assumptions.retirement_year());
    let issues = Signal::derive(move || {
        plan.issues.with(|issues| {
            plan.draft.with(|p| {
                issues
                    .iter()
                    .map(|i| ShownIssue {
                        path: i.path.clone(),
                        place: describe_path(p, &i.path),
                        message: i.message.clone(),
                    })
                    .collect::<Vec<_>>()
            })
        })
    });
    let on_show_issue = Callback::new(move |path: String| plan.show_field.set(Some(path)));
    let year_over = Signal::derive(move || plan.draft.with(|p| year_to_close(p, today())));
    let on_close_year = Callback::new(move |()| plan.closing_year.set(true));
    // The same on the overview and in all charts of the projection.
    let case = plan.case;
    match view {
        PlanView::Overview => view! {
            <CloseYearDialog plan />
            <ChecksPanel checks issues on_show_issue year_over on_close_year />
            <RetirementNotice plan />
            <CaseStatus evaluated=plan.evaluated active=case />
            <BondsCard evaluated=plan.evaluated />
        }
        .into_any(),
        PlanView::Risk => view! {
            <CloseYearDialog plan />
            <ChecksPanel checks issues on_show_issue year_over on_close_year />
            <LikelihoodCard evaluated=plan.evaluated />
            <SaferCard evaluated=plan.evaluated />
            <EventsCard evaluated=plan.evaluated />
            <FundCards evaluated=plan.evaluated />
        }
        .into_any(),
        PlanView::Inputs => view! {
            <CloseYearDialog plan />
            <RetirementNotice plan />
            {move || match drawdown.get() {
                Some(drawdown) => view! { <DrawdownBadge drawdown /> }.into_any(),
                // Just switched, with inputs still missing: the figures of working life say nothing any more.
                None if plan.draft.with(|p| p.assumptions.is_retired()) => view! {
                    <p class="pension-badge" role="status">
                        <span>{tr("Fülle die markierten Felder aus, dann zeigt sich, ob dein Vermögen wächst oder schrumpft.", "Fill in the marked fields to see whether your wealth is growing or shrinking.")}</span>
                    </p>
                }.into_any(),
                None => view! { <PensionBadge summary /> }.into_any(),
            }}
            <ChecksPanel checks issues on_show_issue year_over on_close_year />
            <PlanForm editor=plan />
            <FieldFocus plan />
        }
        .into_any(),
        PlanView::Projection => view! {
            <CloseYearDialog plan />
            <ChecksPanel checks issues on_show_issue year_over on_close_year />
            <CaseChoice evaluated=plan.evaluated active=case note=tr("Alle Diagramme und die Anlagen darunter gelten für den gewählten Fall, in Franken des jeweiligen Jahres. Die Zahl im Umschalter sagt, wie gut es damit im Alter reicht. Das sind Beispiele, keine Vorhersagen.", "All charts and the investments below are for the chosen case, in francs of the respective year. The figure in the switch says how well it lasts in retirement. These are examples, not predictions.") />
            <WealthChart evaluated=plan.evaluated active=case />
            {move || {
                let table = move |i: usize| plan.evaluated.with(|(p, e)| {
                    let (case, assets) = (Scenario::CASES[i], p.assets.clone());
                    if e.drawdown.is_some() {
                        view! { <RetiredAssetsTable total=e.summary.wealth.current rows=case_assets(p, case) assets /> }.into_any()
                    } else {
                        let summary = case_summary(p, case, today());
                        view! { <AssetSummaryTable summary retirement_year=p.assumptions.retirement_year() assets /> }.into_any()
                    }
                });
                view! { <AssetsCard active=case table /> }
            }}
            <AssetCasesCard evaluated=plan.evaluated active=case />
            {move || match drawdown.get() {
                Some(drawdown) => view! {
                    <NeedCard drawdown=drawdown.clone() />
                    <AllFigures content=move || view! { <DrawdownTable drawdown=drawdown.clone() /> } />
                }.into_any(),
                None => {
                    let projection = projection.get();
                    let growth = plan.evaluated.with(|(p, _)| yearly_growth(p, &projection));
                    // Working life here, so every case is one too.
                    let cases = plan.evaluated.with(|(p, _)| {
                        Scenario::CASES.map(|s| match scenario_course(p, s, today()) {
                            Course::Working(cased) => cased,
                            Course::Retired(_) => projection.clone(),
                        })
                    });
                    let growths = plan.evaluated.with(|(p, _)| cases.each_ref().map(|c| yearly_growth(p, c)));
                    let growing = plan.evaluated.with(|(p, _)| {
                        let fund = emergency_fund_id(p);
                        p.assets.iter().filter(|a| Some(a.id.as_str()) != fund).cloned().collect::<Vec<_>>()
                    });
                    let (taxes, canton, deducted) = plan.evaluated.with(|(p, _)| {
                        let a = &p.assumptions;
                        let taxes = cases.each_ref().map(|c| yearly_wealth_tax(p, c));
                        (taxes, a.canton().map(|c| c.name()), a.pays_wealth_tax())
                    });
                    view! {
                        <GrowthCard cases=growths active=case />
                        <GoalCard cases retirement_year=retirement_year() active=case />
                        <WealthTaxCard cases=taxes canton deducted active=case />
                        <AllFigures content=move || view! {
                            <ProjectionTable projection=projection.clone() growth=growth.clone() assets=growing.clone() />
                        } />
                    }.into_any()
                }
            }}
        }
        .into_any(),
        PlanView::Returns => {
            // Out here, so the choice survives an edit in the history.
            let shown = RwSignal::new(None);
            view! {
            <CloseYearDialog plan />
            <ChecksPanel checks issues on_show_issue year_over on_close_year />
            {move || plan.evaluated.with(|(_, e)| view! { <ReturnsView performance=e.performance.clone() shown /> })}
            <HistoryCard editor=plan />
            <FieldFocus plan />
        }
        .into_any()
        }
    }
}

/// Under «Plan» and «Rendite»: scrolls to and focuses the field a notice asked for.
#[component]
fn FieldFocus(plan: PlanDraft) -> impl IntoView {
    Effect::new(move |_| {
        if let Some(path) = plan.show_field.get() {
            // After this render, so the field exists.
            set_timeout(
                move || {
                    focus_field(&path);
                    plan.show_field.set(None);
                },
                std::time::Duration::ZERO,
            );
        }
    });
}

/// Switches to the view with the field whenever one is to be shown: the history is under «Rendite».
pub fn follow_field_requests(plan: PlanDraft, show: impl Fn(PlanView) + 'static) {
    Effect::new(move |_| {
        if let Some(path) = plan.show_field.get() {
            show(if path.starts_with("history.") { PlanView::Returns } else { PlanView::Inputs });
        }
    });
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
                        "Saving cancelled – the version exists but is not in a file yet.",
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
    let is_valid = move || editor.plan.validation.with(Result::is_ok);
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
                {move || if editor.is_dirty.get() {
                    tr("Ungespeicherte Änderungen", "Unsaved changes").to_owned()
                } else {
                    trf!("Version {} · {}", "Version {} · {}", editor.latest.with(|l| l.version), file_status(editor))
                }}
            </span>
            // Only with something to save, so the bar stays small the rest of the time.
            <Show when=move || editor.is_dirty.get()>
                <input class="savebar__note" placeholder=tr("Notiz zur Änderung (optional)", "Note about the change (optional)") maxlength="200"
                    prop:value=move || note.get()
                    on:input=move |ev| note.set(event_target_value(&ev)) />
                <button type="button" class="button button--ghost" disabled=move || editor.busy.get() on:click=discard>
                    {tr("Verwerfen", "Discard")}
                </button>
            </Show>
            <button type="button" class="button button--primary" disabled=move || !can_save() || editor.busy.get() on:click=save>
                {tr("Speichern", "Save")}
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
            <h2>{tr("Versionen", "Versions")}</h2>
            <p class="muted">
                {tr("Jede Speicherung wird als neue Version in der Datei abgelegt – nichts wird überschrieben. ", "Every time you save, a new version is added to the file – nothing is overwritten. ")}
                {tr("Wiederherstellen legt den alten Stand als neue Version an.", "Restoring adds the old state as a new version.")}
            </p>
            <button type="button" class="button" on:click=move |_| editor.download_copy()>{tr("Kopie der Datei herunterladen", "Download a copy of the file")}</button>
            <ol class="revisions">
                {move || editor.document.with(|d| d.revisions.iter().rev().cloned().map(row).collect_view())}
            </ol>
        </section>
    }
}

#[component]
pub fn DocumentWorkspace(session: Session, #[prop(into)] on_close: Callback<()>) -> impl IntoView {
    let editor = Editor::new(session);
    let history = History::new(editor.plan.draft, keep_mine);
    let tab = RwSignal::new(Tab::Plan(PlanView::Overview));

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

    let plan = editor.plan;
    follow_field_requests(plan, move |view| {
        // Setting the same tab again would build it anew and close what is being edited.
        if tab.get_untracked() != Tab::Plan(view) {
            tab.set(Tab::Plan(view));
        }
    });
    // A new tab fades in.
    let content = move || {
        let view = match tab.get() {
            Tab::Revisions => view! { <RevisionList editor /> }.into_any(),
            Tab::Plan(view) => plan_view(plan, view),
        };
        view! { <div class="tab-panel">{view}</div> }
    };
    let tab_row = NodeRef::<leptos::html::Nav>::new();
    slide_marker(move || tab_row.get().map(Into::into), move || tab.track());

    view! {
        <main class="app">
            <header class="header">
                <div class="header__title">
                    <AppMenu title=Signal::derive(move || editor.document.with(|d| d.name.clone())) on_start=close start_label=tr("Schliessen, zur Startseite", "Close, to the start page") spaces=false />
                    <span class="header__status">{history_buttons(history)} <AccountLink /></span>
                </div>
                <nav class="tabs" role="tablist" node_ref=tab_row>
                    {plan_tabs().into_iter().map(|(v, label)| (Tab::Plan(v), label))
                        .chain([(Tab::Revisions, tr("Versionen", "Versions"))])
                        .map(|(id, label)| view! {
                        <button type="button" role="tab" aria-selected=move || (tab.get() == id).to_string()
                            class="tab" class:tab--active=move || tab.get() == id on:click=move |_| tab.set(id)>
                            {tab_face(label)}
                        </button>
                    }).collect_view()}
                </nav>
            </header>
            <SaveBar editor />
            {content}
        </main>
    }
}
