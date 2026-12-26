//! Edits one document: the draft is validated and evaluated live; saving
//! appends a version and writes the file, refusing to overwrite a file that
//! was changed elsewhere in the meantime.

use finanzapp_core::storage::{
    PlanDocument, Revision, append_revision, file_name_for, is_changed_elsewhere, latest_revision, parse_document,
    restore_revision, serialize_document,
};
use std::time::Duration;

use finanzapp_core::{FinancialPlan, PlanEvaluation};
use leptos::prelude::*;
use leptos::task::spawn_local;
use wasm_bindgen::JsValue;

use crate::browser::{describe_js_error, now_iso, set_unsaved_work};
use crate::draft::PlanDraft;
use spaces_web::file_access::{FileTarget, choose_save_target, deliver_file, is_abort_error};
use crate::working_copy::store_working_copy;

/// An opened or newly created document together with where it is saved.
#[derive(Clone, Debug)]
pub struct Session {
    pub document: PlanDocument,
    /// None until the document is saved for the first time.
    pub target: Option<FileTarget>,
    pub file_name: String,
    pub saved_to_file: bool,
    /// Draft restored from the working copy, if any.
    pub draft: Option<FinancialPlan>,
}

#[derive(Clone, Debug, PartialEq)]
pub enum SaveProblem {
    Conflict(Box<PlanDocument>),
    Cancelled,
    Error(String),
}

fn problem_from(error: JsValue) -> SaveProblem {
    if is_abort_error(&error) { SaveProblem::Cancelled } else { SaveProblem::Error(describe_js_error(&error)) }
}

/// The last valid plan and its figures.
pub type Evaluated = (FinancialPlan, PlanEvaluation);

/// All state of the open document. Every field is a cheap, copyable handle.
#[derive(Clone, Copy)]
pub struct Editor {
    pub document: RwSignal<PlanDocument>,
    /// The draft with its validation and figures.
    pub plan: PlanDraft,
    pub file_name: RwSignal<String>,
    pub saved_to_file: RwSignal<bool>,
    pub overwrites_in_place: RwSignal<bool>,
    pub problem: RwSignal<Option<SaveProblem>>,
    pub busy: RwSignal<bool>,
    pub latest: Memo<Revision>,
    pub is_dirty: Memo<bool>,
    pub has_unsaved_work: Memo<bool>,
    target: StoredValue<Option<FileTarget>, LocalStorage>,
    /// The state last read from or written to the file, for conflict detection.
    baseline: StoredValue<Option<PlanDocument>>,
}

impl Editor {
    pub fn new(session: Session) -> Self {
        let initial_draft = session.draft.unwrap_or_else(|| latest_revision(&session.document).plan.clone());
        let fallback_plan = latest_revision(&session.document).plan.clone();
        let baseline = StoredValue::new(session.target.is_some().then(|| session.document.clone()));
        let overwrites_in_place = RwSignal::new(session.target.as_ref().is_some_and(FileTarget::overwrites_in_place));
        let document = RwSignal::new(session.document);
        let draft = RwSignal::new(initial_draft);
        let saved_to_file = RwSignal::new(session.saved_to_file);

        let latest = Memo::new(move |_| document.with(|d| latest_revision(d).clone()));
        let plan = PlanDraft::new(draft, fallback_plan);
        let is_dirty = Memo::new(move |_| draft.with(|plan| latest.with(|l| *plan != l.plan)));
        let has_unsaved_work = Memo::new(move |_| is_dirty.get() || !saved_to_file.get());

        let editor = Editor {
            document,
            plan,
            file_name: RwSignal::new(session.file_name),
            saved_to_file,
            overwrites_in_place,
            problem: RwSignal::new(None),
            busy: RwSignal::new(false),
            latest,
            is_dirty,
            has_unsaved_work,
            target: StoredValue::new_local(session.target),
            baseline,
        };

        keep_working_copy(editor);
        Effect::new(move |_| set_unsaved_work(has_unsaved_work.get()));
        on_cleanup(|| set_unsaved_work(false));
        editor
    }

    pub fn discard(&self) {
        self.plan.draft.set(self.latest.get_untracked().plan);
    }

    pub fn save(&self, note: &str) {
        if let Ok(plan) = self.plan.validation.get_untracked()
            && let Ok(next) = self.document.with_untracked(|d| append_revision(d, &plan, note, &now_iso()))
        {
            self.persist(next, true);
        }
    }

    pub fn restore(&self, version: u32) {
        if let Ok(next) = self.document.with_untracked(|d| restore_revision(d, version, &now_iso())) {
            self.plan.draft.set(latest_revision(&next).plan.clone());
            self.persist(next, true);
        }
    }

    /// Writes the current document again, e.g. after a cancelled save.
    pub fn save_again(&self) {
        self.persist(self.document.get_untracked(), true);
    }

    /// Conflict: take the file from disk and drop the local versions.
    pub fn reload_from_disk(&self, on_disk: PlanDocument) {
        self.baseline.set_value(Some(on_disk.clone()));
        self.plan.draft.set(latest_revision(&on_disk).plan.clone());
        self.document.set(on_disk);
        self.saved_to_file.set(true);
        self.problem.set(None);
    }

    /// Conflict: overwrite the file on disk with the local document.
    pub fn overwrite_disk(&self) {
        self.persist(self.document.get_untracked(), false);
    }

    pub fn download_copy(&self) {
        let document = self.document.get_untracked();
        spawn_local(async move {
            let _ = deliver_file(&file_name_for(&document), &serialize_document(&document)).await;
        });
    }

    /// Keeps `next` as the current document and writes it to its file.
    fn persist(&self, next: PlanDocument, check_conflicts: bool) {
        let editor = *self;
        editor.document.set(next.clone());
        editor.saved_to_file.set(false);
        editor.problem.set(None);
        editor.busy.set(true);
        spawn_local(async move {
            if let Err(problem) = editor.write(next, check_conflicts).await {
                editor.problem.set(Some(problem));
            }
            editor.busy.set(false);
        });
    }

    async fn write(self, next: PlanDocument, check_conflicts: bool) -> Result<(), SaveProblem> {
        let target = match self.target.get_value() {
            Some(target) => target,
            None => match choose_save_target(&file_name_for(&next)).await.map_err(problem_from)? {
                Some(target) => target,
                None => return Err(SaveProblem::Cancelled),
            },
        };

        if check_conflicts
            && let Some(baseline) = self.baseline.get_value()
            && let Some(content) = target.read().await
        {
            let content = content.map_err(problem_from)?;
            let on_disk = parse_document(&content, target.file_name(), &now_iso())
                .map_err(|error| SaveProblem::Error(error.to_string()))?;
            if is_changed_elsewhere(&baseline, &on_disk) {
                return Err(SaveProblem::Conflict(Box::new(on_disk)));
            }
        }

        target.write(&serialize_document(&next)).await.map_err(problem_from)?;
        self.baseline.set_value(Some(next));
        self.file_name.set(target.file_name().to_owned());
        self.overwrites_in_place.set(target.overwrites_in_place());
        self.target.set_value(target.overwrites_in_place().then_some(target));
        self.saved_to_file.set(true);
        Ok(())
    }
}

/// Typing pauses this long before the working copy is written.
const WORKING_COPY_DELAY: Duration = Duration::from_millis(500);

/// Writes the working copy shortly after each change, rather than on every
/// keystroke; when the page is hidden or closed, and when the editor goes away
/// with unsaved work, it is written at once.
fn keep_working_copy(editor: Editor) {
    let pending: StoredValue<Option<TimeoutHandle>> = StoredValue::new(None);
    let write_now = move || {
        if let Some(handle) = pending.try_update_value(Option::take).flatten() {
            handle.clear();
        }
        editor.document.try_with_untracked(|d| {
            editor.plan.draft.with_untracked(|p| {
                store_working_copy(d, p, &editor.file_name.get_untracked(), editor.saved_to_file.get_untracked())
            })
        });
    };
    Effect::new(move |_| {
        editor.document.track();
        editor.plan.draft.track();
        editor.file_name.track();
        editor.saved_to_file.track();
        if let Some(handle) = pending.get_value() {
            handle.clear();
        }
        pending.set_value(set_timeout_with_handle(write_now, WORKING_COPY_DELAY).ok());
    });

    // The draft may have changed before the effect above ran, so always write.
    let on_hide = window_event_listener_untyped("pagehide", move |_| write_now());
    let on_hidden = window_event_listener_untyped("visibilitychange", move |_| {
        if document().visibility_state() == web_sys::VisibilityState::Hidden {
            write_now();
        }
    });
    on_cleanup(move || {
        on_hide.remove();
        on_hidden.remove();
        // Without unsaved work the working copy was cleared on purpose.
        if editor.has_unsaved_work.try_get_untracked() == Some(true) {
            write_now();
        } else if let Some(handle) = pending.try_update_value(Option::take).flatten() {
            handle.clear();
        }
    });
}
