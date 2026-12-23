//! One space's document, shared by several devices: edits are saved
//! automatically, changes from other devices are picked up regularly and
//! merged if both sides changed something at the same time.

use std::cell::Cell;
use std::rc::Rc;
use std::time::Duration;

use leptos::prelude::*;
use leptos::task::spawn_local;
use spaces_core::offline::{Pending, make_copy, open_copy, reapply};
use spaces_core::space::{Member, leave_space, load_space, save_space, with_member};
use spaces_core::{Error, Space, SpaceDocument, Synced, ValidationIssue};
use web_sys::CryptoKey;

use crate::browser::{clear_after_a_moment, is_visible, now_iso, pause, set_unsaved_work};
use crate::device::store_seen_revision;
use crate::history::History;
use crate::offline::{load_copy, store_copy};
use crate::store::Store;
use crate::web_crypto::WebCrypto;

/// Every save is a commit in the data repository, so typing must not save each
/// pause. A finished step (closing a dialog, a click in the plan) is saved
/// shortly after; anything else at the latest this long after the last change.
const IDLE_SAVE_DELAY: Duration = Duration::from_secs(30);
/// After a finished step; several clicks in a row become one save.
const STEP_SAVE_DELAY: Duration = Duration::from_secs(5);
/// After a failed save, try again after this long.
const RETRY_DELAY: Duration = Duration::from_secs(15);
/// How often to look for changes made on other devices.
const POLL_INTERVAL: Duration = Duration::from_secs(30);
/// The copy on the device follows the edits this long after the last one.
const COPY_DELAY: Duration = Duration::from_secs(1);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SyncStatus {
    Saved,
    Pending,
    Saving,
    Invalid,
    Error,
    /// No connection: edits stay on this device and are sent once it is back.
    Offline,
}

/// Something to tell under the header that is no error. Goes away by itself.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Notice {
    /// Edits of last time were found on this device: until they are saved.
    Restored,
    /// Another device changed something: for a moment.
    ChangedElsewhere,
    /// The same, merged with the edits made here.
    Merged,
}

impl Notice {
    pub fn text(self) -> &'static str {
        match self {
            Notice::Restored => "Änderungen, die noch nicht gesendet waren, sind wieder da und werden gespeichert.",
            Notice::ChangedElsewhere => {
                "Auf einem anderen Gerät wurde etwas geändert. Du siehst jetzt den neusten Stand."
            }
            Notice::Merged => "Änderungen von einem anderen Gerät wurden mit deinen zusammengeführt.",
        }
    }
}

/// Whether the draft can be saved, and what is wrong with it otherwise.
pub type Checked<D> = Result<D, Vec<ValidationIssue>>;

/// What the editors of all apps need: `Send + Sync` for signals.
pub trait Doc: SpaceDocument + Send + Sync {}
impl<D: SpaceDocument + Send + Sync> Doc for D {}

pub struct SpaceEditor<D: Doc> {
    pub synced: RwSignal<Synced<D>>,
    pub draft: RwSignal<D>,
    /// The space's name; a change is saved like an edit of the document.
    pub name: RwSignal<String>,
    pub validation: Memo<Checked<D>>,
    pub status: Memo<SyncStatus>,
    pub error: RwSignal<Option<String>>,
    pub notice: RwSignal<Option<Notice>>,
    /// The repository could not be reached the last time it was tried.
    pub offline: RwSignal<bool>,
    saving: RwSignal<bool>,
    /// A finished step is waiting to be saved.
    step_done: RwSignal<bool>,
    busy: StoredValue<bool>,
    pub store: StoredValue<Rc<Store>, LocalStorage>,
    pub space: StoredValue<Space<CryptoKey>, LocalStorage>,
    /// This device's person, written into the space's list of members with the next save.
    member: StoredValue<Option<Member>>,
    /// Undo and redo of this person's edits.
    pub history: History<D>,
}

impl<D: Doc> Clone for SpaceEditor<D> {
    fn clone(&self) -> Self {
        *self
    }
}

impl<D: Doc> Copy for SpaceEditor<D> {}

impl<D: Doc> SpaceEditor<D> {
    pub fn new(store: Rc<Store>, space: Space<CryptoKey>, initial: Synced<D>) -> Self {
        let draft = RwSignal::new(initial.document.clone());
        let name = RwSignal::new(initial.name.clone());
        let synced = RwSignal::new(initial);
        let saving = RwSignal::new(false);
        let error = RwSignal::new(None::<String>);
        let offline = RwSignal::new(false);
        let validation = Memo::new(move |_| draft.with(D::check));
        let dirty =
            Memo::new(move |_| synced.with(|s| draft.with(|d| *d != s.document) || name.with(|n| n.trim() != s.name)));
        let status = Memo::new(move |_| {
            if saving.get() {
                SyncStatus::Saving
            } else if offline.get() {
                SyncStatus::Offline
            } else if error.with(Option::is_some) {
                SyncStatus::Error
            } else if !dirty.get() {
                SyncStatus::Saved
            } else if validation.with(Result::is_ok) {
                SyncStatus::Pending
            } else {
                SyncStatus::Invalid
            }
        });
        let editor = SpaceEditor {
            synced,
            draft,
            name,
            validation,
            status,
            error,
            notice: RwSignal::new(None),
            offline,
            saving,
            step_done: RwSignal::new(false),
            busy: StoredValue::new(false),
            store: StoredValue::new_local(store),
            space: StoredValue::new_local(space),
            member: StoredValue::new(None),
            history: History::new(draft, D::merge),
        };

        // Remember the newest revision seen, so an older file is noticed later, also after a restart.
        Effect::new(move |_| {
            let id = editor.space.with_value(|h| h.id.clone());
            synced.with(|s| store_seen_revision(&id, &s.kdf.salt, s.revision));
        });

        // The switcher shows the name the space has now.
        if let Some(spaces) = use_context::<crate::state::Spaces>() {
            Effect::new(move |_| {
                let id = editor.space.with_value(|s| s.id.clone());
                let saved = synced.with(|s| s.name.clone());
                if !saved.is_empty() {
                    spaces.set_label(&id, &saved);
                }
            });
        }

        // Save automatically: soon after a finished step, otherwise once the edits have rested a while.
        Effect::new(move |_| {
            draft.track();
            name.track();
            if !dirty.get() || validation.with(Result::is_err) || saving.get() {
                return;
            }
            let delay = if error.with(Option::is_some) || offline.get() {
                RETRY_DELAY
            } else if editor.step_done.get() {
                STEP_SAVE_DELAY
            } else {
                IDLE_SAVE_DELAY
            };
            if let Ok(handle) = set_timeout_with_handle(move || editor.save_now(), delay) {
                on_cleanup(move || handle.clear());
            }
        });

        // Look for changes from other devices regularly and whenever the app comes back to the front.
        if let Ok(handle) = set_interval_with_handle(
            move || {
                if is_visible() {
                    editor.refresh();
                }
            },
            POLL_INTERVAL,
        ) {
            on_cleanup(move || handle.clear());
        }
        let on_visibility = move |_| {
            if is_visible() {
                editor.refresh();
            } else {
                editor.save_now(); // leaving the app: save right away
            }
        };
        let visibility = window_event_listener_untyped("visibilitychange", on_visibility);
        let focus = window_event_listener_untyped("focus", on_visibility);
        // A phone may close the page without a visibility change.
        let page_hide = window_event_listener_untyped("pagehide", move |_| editor.save_now());
        // Back online: send what waited, then look for changes.
        let online = window_event_listener_untyped("online", move |_| {
            editor.save_now();
            editor.refresh();
        });
        on_cleanup(move || {
            visibility.remove();
            focus.remove();
            page_hide.remove();
            online.remove();
        });

        editor.keep_offline_copy(dirty);
        editor.clear_notices(dirty);

        Effect::new(move |_| set_unsaved_work(dirty.get()));
        on_cleanup(|| set_unsaved_work(false));
        editor
    }

    /// Notes who uses this device; true if the space's list of members lacks them (then save once).
    pub fn set_member(&self, member: Option<Member>) -> bool {
        self.member.set_value(member);
        self.missing_member(&self.synced.get_untracked()).is_some()
    }

    /// The list of members with this device's person in it, if they are missing.
    fn missing_member(&self, synced: &Synced<D>) -> Option<Vec<Member>> {
        self.member.with_value(|m| m.as_ref().and_then(|m| with_member(&synced.members, m)))
    }

    /// The space has a new key (see `rekey_space`): what is saved from now on uses it.
    pub fn rekeyed(&self, space: Space<CryptoKey>, synced: Synced<D>) {
        self.space.set_value(space);
        self.synced.set(synced);
    }

    /// A step is finished (dialog closed, click in the plan): save soon instead of waiting.
    pub fn step_done(&self) {
        self.step_done.set(true);
        self.history.seal();
    }

    /// Takes back the newest edit; saved soon after.
    pub fn undo(&self) {
        if self.history.undo() {
            self.step_done.set(true);
        }
    }

    /// Does the edit undone last again; saved soon after.
    pub fn redo(&self) {
        if self.history.redo() {
            self.step_done.set(true);
        }
    }

    /// Makes another document (an older version, an imported file) the current one; it is saved right after.
    pub fn replace(&self, document: D) {
        self.draft.set(document);
        self.step_done();
    }

    /// Keeps the encrypted copy on this device up to date: the state last
    /// synced plus the edits not sent yet. First puts back edits from the
    /// copy that were not sent last time (merged with what others saved since).
    fn keep_offline_copy(self, dirty: Memo<bool>) {
        let restored = RwSignal::new(false);
        let id = self.space.with_value(|s| s.id.clone());
        spawn_local({
            let id = id.clone();
            async move {
                self.restore_unsent(&id).await;
                restored.try_set(true);
            }
        });

        // Writes may finish out of order; only the newest is kept.
        let generation = Rc::new(Cell::new(0u64));
        Effect::new(move |_| {
            let synced = self.synced.get();
            let draft = dirty.get().then(|| Pending { document: self.draft.get(), name: self.name.get() });
            if !restored.get() {
                return;
            }
            let (id, generation) = (id.clone(), generation.clone());
            let ticket = generation.get() + 1;
            generation.set(ticket);
            let write = move || {
                let space = self.space.get_value();
                spawn_local(async move {
                    let Ok(copy) = make_copy(&WebCrypto, &space, &synced, draft.as_ref()).await else { return };
                    if generation.get() == ticket {
                        store_copy(&id, &copy).await;
                    }
                });
            };
            if let Ok(handle) = set_timeout_with_handle(write, COPY_DELAY) {
                on_cleanup(move || handle.clear());
            }
        });
    }

    /// Takes notices away once they have served: «not sent yet» when everything
    /// is saved, the others after a moment.
    fn clear_notices(self, dirty: Memo<bool>) {
        let notice = self.notice;
        Effect::new(move |_| match notice.get() {
            None => {}
            Some(Notice::Restored) => {
                if !dirty.get() {
                    notice.set(None);
                }
            }
            Some(_) => clear_after_a_moment(notice),
        });
    }

    async fn restore_unsent(self, id: &str) {
        let Some(copy) = load_copy(id).await else { return };
        if copy.draft.is_none() {
            return;
        }
        let space = self.space.get_value();
        let Ok((base, Some(pending))) = open_copy::<_, D>(&WebCrypto, &space, &copy, 0).await else { return };
        let Some(current) = self.synced.try_get_untracked() else { return };
        let unchanged = self.draft.with_untracked(|d| *d == current.document);
        if !unchanged {
            return; // edited already in the meantime: keep that
        }
        let Pending { document, name } = reapply(&base, pending, &current);
        if document == current.document && name.trim() == current.name {
            return;
        }
        self.history.rebase(&document);
        self.draft.set(document);
        self.name.set(name);
        self.step_done.set(true);
        self.notice.set(Some(Notice::Restored));
    }

    pub fn save_now(&self) {
        let editor = *self;
        spawn_local(async move { editor.save().await });
    }

    /// Opened from the copy on this device: loads the newest state, then saves
    /// once if `save` (see [`crate::components::gate::Opened::editor`]).
    pub(crate) fn catch_up(&self, save: bool) {
        let editor = *self;
        spawn_local(async move {
            editor.load_latest().await;
            let reached = editor.offline.try_get_untracked() == Some(false)
                && editor.error.try_with_untracked(Option::is_none) == Some(true);
            if save && reached {
                editor.save().await;
            }
        });
    }

    pub fn refresh(&self) {
        let editor = *self;
        spawn_local(async move { editor.load_latest().await });
    }

    /// Renames the space; saved soon after.
    pub fn rename(&self, name: &str) {
        self.name.set(name.trim().to_owned());
        self.step_done.set(true);
    }

    async fn save(self) {
        let Some(document) = self.draft.try_get_untracked() else { return };
        let Ok(valid) = document.check() else { return };
        let name = self.name.get_untracked().trim().to_owned();
        let base = self.synced.get_untracked();
        let joining = self.missing_member(&base).and_then(|_| self.member.get_value());
        // Unchanged, but the file lacks the name in plain text or this person: save once to write it.
        let unchanged =
            document == base.document && name == base.name && !base.needs_listed_name() && joining.is_none();
        if self.busy.get_value() || unchanged {
            return;
        }
        self.busy.set_value(true);
        self.saving.set(true);
        let store = self.store.get_value();
        let space = self.space.get_value();
        match save_space(&*store, &WebCrypto, &space, &base, &name, valid, joining.as_ref(), &now_iso()).await {
            Ok(result) => {
                self.synced.set(result.synced.clone());
                // A rename typed while saving stays; otherwise take the saved name (maybe from another device).
                if self.name.get_untracked().trim() == name {
                    self.name.set(result.synced.name.clone());
                }
                self.step_done.set(false);
                // Keep edits made while saving: merge them onto what was saved.
                let history = self.history;
                self.draft.update(|current| {
                    *current = if *current == document {
                        result.synced.document.clone()
                    } else {
                        D::merge(&document, current, &result.synced.document)
                    };
                    history.rebase(current);
                });
                self.error.set(None);
                self.offline.set(false);
                if result.merged {
                    self.notice.set(Some(Notice::Merged));
                }
            }
            Err(error) => self.failed(error),
        }
        self.busy.set_value(false);
        self.saving.set(false);
    }

    /// Takes `me` out of the space, after sending what is not saved yet. The
    /// editor does nothing any more then: it is about to be closed.
    pub async fn leave(self, me: &Member) -> Result<(), Error> {
        // Saving or loading may be under way: that comes first.
        for _ in 0..40 {
            if !self.busy.get_value() {
                break;
            }
            pause(Duration::from_millis(250)).await;
        }
        self.save().await;
        let unsent =
            self.draft.with_untracked(|d| d.check().is_ok() && self.synced.with_untracked(|s| *d != s.document));
        if unsent || self.busy.get_value() {
            let reason = if self.offline.get_untracked() {
                "Es gibt gerade keine Verbindung.".into()
            } else {
                self.error.get_untracked().unwrap_or_else(|| "Versuche es gleich nochmals.".into())
            };
            return Err(Error::Other(format!("Deine letzten Änderungen sind noch nicht gespeichert. {reason}")));
        }
        self.busy.set_value(true);
        let (store, space) = (self.store.get_value(), self.space.get_value());
        let revision = self.synced.with_untracked(|s| s.revision);
        let result = leave_space::<_, D>(&*store, &WebCrypto, &space, revision, me, &now_iso()).await;
        if result.is_err() {
            self.busy.try_set_value(false);
        }
        result
    }

    /// Loads changes made elsewhere, unless there is unsaved work (which is merged when it is saved).
    async fn load_latest(self) {
        let unchanged = || {
            self.synced.with_untracked(|s| {
                self.draft.with_untracked(|d| *d == s.document) && self.name.with_untracked(|n| n.trim() == s.name)
            })
        };
        if self.busy.try_get_value() != Some(false) || !unchanged() {
            return;
        }
        self.busy.set_value(true);
        let store = self.store.get_value();
        let space = self.space.get_value();
        let current = self.synced.get_untracked();
        // Rejects a file older than the one this device has: someone wrote an old version back.
        let result = load_space::<_, D>(&*store, &WebCrypto, &space, current.revision).await;
        match result.and_then(|latest| latest.ok_or(Error::MissingSpace)) {
            Ok(latest) => {
                if latest.sha != current.sha && unchanged() {
                    self.history.rebase(&latest.document);
                    self.draft.set(latest.document.clone());
                    self.name.set(latest.name.clone());
                    self.synced.set(latest);
                    self.notice.set(Some(Notice::ChangedElsewhere));
                }
                self.error.set(None);
                self.offline.set(false);
            }
            Err(error) => self.failed(error),
        }
        self.busy.set_value(false);
    }

    /// No connection is not an error: the edits wait on this device.
    fn failed(self, error: Error) {
        if error == Error::Offline {
            self.offline.set(true);
            self.error.set(None);
        } else {
            self.offline.set(false);
            self.error.set(Some(error.to_string()));
        }
    }
}
