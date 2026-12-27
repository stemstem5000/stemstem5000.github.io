//! A plan kept in a JSON file on this device, saved by hand – like the budget app.

use leptos::prelude::*;
use mahlzeiten_core::storage::plan_document::{Revision, latest_revision};
use spaces_core::lang::tr;
use spaces_core::trf;
use spaces_web::components::info::Info;
use spaces_web::components::start::AccountLink;
use spaces_web::history::{History, history_buttons, keep_mine};

use super::plan_editor::{PlanEditor, download_plan_copy, today_signal};
use crate::browser::{confirm, format_date_time};
use crate::doc_editor::{DocEditor, SaveProblem, Session};
use crate::plan_ctx::PlanCtx;
use crate::working_copy::clear_working_copy;
use recipe_web::photos::PhotoSource;

fn file_status(editor: DocEditor) -> String {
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
fn ProblemBanner(editor: DocEditor) -> impl IntoView {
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
                        "Saving cancelled – the version exists, but is not in a file yet.",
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
fn SaveBar(editor: DocEditor) -> impl IntoView {
    let note = RwSignal::new(String::new());
    let is_valid = move || editor.validation.with(Result::is_ok);
    let dirty = move || editor.is_dirty.get();
    // A new plan, or one whose last save was cancelled, is written without changes.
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
                    trf!("Version {} · {}", "Version {} · {}", editor.latest.with(|l| l.version), file_status(editor))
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
fn RevisionList(editor: DocEditor) -> impl IntoView {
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

#[component]
pub fn LocalWorkspace(session: Session, #[prop(into)] on_close: Callback<()>) -> impl IntoView {
    let editor = DocEditor::new(session);
    let history = History::new(editor.draft, keep_mine);
    let today = today_signal();
    let ctx = PlanCtx::new(editor.draft, editor.validation, today);

    let close = move || {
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
    let title = Signal::derive(move || editor.document.with(|d| d.name.clone()));
    let copy = move |_| {
        download_plan_copy(
            editor.document.with_untracked(|d| d.name.clone()),
            editor.draft.get_untracked(),
            PhotoSource::Local,
        );
    };

    view! {
        <PlanEditor title mode_label=tr("Datei", "File") ctx photos=PhotoSource::Local
            invalid_note=tr("Speichern geht erst, wenn alle Eingaben gültig sind:", "You can only save when all entries are valid:") on_close=close
            bar=move || view! { <SaveBar editor /> } status=move || view! { {history_buttons(history)} <span class="tag">{tr("Datei", "File")}</span> <AccountLink /> }
            versions=move || view! {
                <section class="card">
                    <h2>{tr("Lesbare Kopie", "Readable copy")}</h2>
                    <p class="muted">{tr("Nur der aktuelle Stand, ohne Versionen – z. B. um den Plan als Vorlage weiterzugeben.", "Only the current state, without versions – e.g. to pass the plan on as a template.")}</p>
                    <button type="button" class="button" on:click=copy>{tr("Kopie herunterladen", "Download copy")}</button>
                </section>
                <RevisionList editor />
            } />
    }
}
