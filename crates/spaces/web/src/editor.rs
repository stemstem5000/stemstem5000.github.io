//! One space's document, shared by several devices: edits are saved
//! automatically, changes from other devices are picked up regularly and
//! merged if both sides changed something at the same time.

use spaces_core::lang::tr;
use spaces_core::trf;
use std::cell::Cell;
use std::rc::Rc;
use std::time::Duration;

use leptos::prelude::*;
use leptos::task::spawn_local;
use spaces_core::offline::{Pending, make_copy, open_copy, reapply};
use spaces_core::space::{
    EditStamp, Invited, Member, change_people, changed_elsewhere, leave_space, load_space, merge_edits,
    open_space_file, read_space_file, save_space_with, with_member,
};
use spaces_core::{Crypto, Error, Space, SpaceDocument, Synced, ValidationIssue};
use web_sys::CryptoKey;

use crate::account::{key_from_account, reload};
use crate::browser::{clear_after_a_moment, is_visible, now_iso, pause, set_unsaved_work};
use crate::device::{is_own_editor, note_editor, store_seen_revision};
use crate::history::History;
use crate::invites::{own_member, renewed_key};
use crate::offline::{load_copy, store_copy};
use crate::store::Store;
use crate::typing::{is_main_tab, typing};
use crate::web_crypto::WebCrypto;

/// A change is saved this long after; several in a row become one save.
const SAVE_DELAY: Duration = Duration::from_secs(5);
/// Every save is a commit in the data repository, so typing must not save each
/// pause: while someone is typing (see [`typing`]), this long after the last letter.
const TYPING_SAVE_DELAY: Duration = Duration::from_secs(30);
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
            Notice::Restored => tr(
                "Änderungen, die noch nicht gesendet waren, sind wieder da und werden gespeichert.",
                "Changes that had not been sent yet are back and are being saved.",
            ),
            Notice::ChangedElsewhere => tr(
                "Auf einem anderen Gerät wurde etwas geändert. Du siehst jetzt den neusten Stand.",
                "Something was changed on another device. You now see the latest version.",
            ),
            Notice::Merged => tr(
                "Änderungen von einem anderen Gerät wurden mit deinen zusammengeführt.",
                "Changes from another device were merged with yours.",
            ),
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
    busy: StoredValue<bool>,
    pub store: StoredValue<Rc<Store>, LocalStorage>,
    pub space: StoredValue<Space<CryptoKey>, LocalStorage>,
    /// This device's person, written into the space's list of members with the next save.
    member: StoredValue<Option<Member>>,
    /// This editor and when the person last edited something, saved along (see `EditStamp`).
    edit: StoredValue<EditStamp>,
    /// Document and name as last seen: whatever differs from it is a new edit.
    noted: StoredValue<(D, String)>,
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
        let noted = StoredValue::new((initial.document.clone(), initial.name.clone()));
        let edit = EditStamp { editor: WebCrypto.random_hex(8), at: String::new() };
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
            busy: StoredValue::new(false),
            store: StoredValue::new_local(store),
            space: StoredValue::new_local(space),
            member: StoredValue::new(None),
            edit: StoredValue::new(edit),
            noted,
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

        // Save automatically: soon, but not in the middle of typing.
        let typing = typing();
        Effect::new(move |_| {
            draft.track();
            name.track();
            if !dirty.get() || validation.with(Result::is_err) || saving.get() {
                return;
            }
            let delay = if error.with(Option::is_some) || offline.get() {
                RETRY_DELAY
            } else if typing.get() {
                TYPING_SAVE_DELAY
            } else {
                SAVE_DELAY
            };
            if let Ok(handle) = set_timeout_with_handle(move || editor.save_now(), delay) {
                on_cleanup(move || handle.clear());
            }
        });

        // Going to another tab of the app: whatever was changed is done.
        let tabs = window_event_listener(leptos::ev::click, move |ev| {
            if is_main_tab(ev.target()) {
                editor.save_now();
            }
        });
        on_cleanup(move || tabs.remove());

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
                // Edits that were stuck come first, onto the newest state; without any, this only looks for changes.
                editor.save_now();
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
        on_cleanup(move || editor.send_on_close());
        editor.clear_notices(dirty);

        Effect::new(move |_| set_unsaved_work(dirty.get()));
        on_cleanup(|| set_unsaved_work(false));
        editor
    }

    /// If the person changed something since the last look, it was just now.
    fn note_edit(self) {
        let Some(document) = self.draft.try_get_untracked() else { return };
        let name = self.name.get_untracked();
        if self.noted.with_value(|(d, n)| *d == document && *n == name) {
            return;
        }
        self.edit.update_value(|e| e.at = now_iso());
        self.noted.set_value((document, name));
    }

    /// Shows a document and name that are no edit of the person: loaded or merged.
    fn show(self, document: D, name: String) {
        self.history.rebase(&document);
        self.noted.set_value((document.clone(), name.clone()));
        self.draft.set(document);
        self.name.set(name);
    }

    /// The list of members with this device's person in it, if they are missing.
    fn missing_member(&self, synced: &Synced<D>) -> Option<Vec<Member>> {
        self.member.with_value(|m| m.as_ref().and_then(|m| with_member(&synced.members, m)))
    }

    /// Makes another document (an older version, an imported file) the current one; it is saved soon after.
    pub fn replace(&self, document: D) {
        self.draft.set(document);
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
            self.draft.track();
            self.name.track();
            self.note_edit();
            let draft = dirty.get().then(|| Pending {
                document: self.draft.get_untracked(),
                name: self.name.get_untracked(),
                edit: self.edit.get_value(),
            });
            if !restored.get() {
                return;
            }
            // A half-typed field cannot be read back: the copy keeps the last state that can.
            if draft.is_some() && self.validation.with_untracked(Result::is_err) {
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
        let store = self.store.get_value();
        let (current, restored) = loop {
            let Some(current) = self.synced.try_get_untracked() else { return };
            // Not sent after all, or was only the answer missing?
            let restored = match reapply(&*store, &WebCrypto, &space, &base, pending.clone(), &current).await {
                Ok(restored) => restored,
                // The history cannot be read now: never drop the edits for that, the newer change still counts.
                Err(_) => Pending {
                    document: merge_edits(&base.document, &pending.document, &pending.edit.at, &current),
                    name: if pending.name.trim() == base.name { current.name.clone() } else { pending.name.clone() },
                    edit: pending.edit.clone(),
                },
            };
            match self.synced.try_with_untracked(|s| s.sha == current.sha) {
                Some(true) => break (current, restored),
                Some(false) => {} // a newer state was loaded meanwhile: again, on top of that
                None => return,
            }
        };
        let Pending { document, name, edit } = restored;
        if document == current.document && name.trim() == current.name {
            return;
        }
        // What was edited here in the meantime is newer still.
        self.note_edit();
        let draft = self.draft.get_untracked();
        let edited_meanwhile = draft != current.document;
        let document = if edited_meanwhile { D::merge(&current.document, &draft, &document) } else { document };
        let edit = if edited_meanwhile { EditStamp { at: now_iso(), ..edit } } else { edit };
        // Goes on as the editor that made them, so a save of theirs is recognised.
        if edit.editor.is_empty() {
            self.edit.update_value(|e| e.at = edit.at);
        } else {
            self.edit.set_value(edit);
        }
        self.show(document, name);
        self.notice.set(Some(Notice::Restored));
        self.save().await;
    }

    /// Another space or the start page is opened: what is not saved yet is sent without
    /// the editor, which is gone by then. The copy on the device has it, should that fail;
    /// the space recognises it as sent the next time (see `rebase_edits`).
    fn send_on_close(self) {
        if self.draft.try_with_untracked(|_| ()).is_none() {
            return;
        }
        self.note_edit();
        let (base, draft) = (self.synced.get_untracked(), self.draft.get_untracked());
        let name = self.name.get_untracked().trim().to_owned();
        let Ok(document) = draft.check() else { return };
        if draft == base.document && name == base.name {
            return;
        }
        let (store, space, edit) = (self.store.get_value(), self.space.get_value(), self.edit.get_value());
        note_editor(&edit.editor);
        spawn_local(async move {
            let pending = Pending { document: draft, name: name.clone(), edit: edit.clone() };
            if let Ok(copy) = make_copy(&WebCrypto, &space, &base, Some(&pending)).await {
                store_copy(&space.id, &copy).await;
            }
            let _ = save_space_with(&*store, &WebCrypto, &space, &base, &name, document, None, &edit, &now_iso()).await;
        });
    }

    /// Whether the space was closed while something was under way.
    fn is_closed(self) -> bool {
        self.synced.try_with_untracked(|_| ()).is_none()
    }

    pub fn save_now(&self) {
        let editor = *self;
        spawn_local(async move { editor.save().await });
    }

    pub fn refresh(&self) {
        let editor = *self;
        spawn_local(async move { editor.load_latest().await });
    }

    /// Renames the space; saved soon after.
    pub fn rename(&self, name: &str) {
        self.name.set(name.trim().to_owned());
    }

    /// The salt that names the space's key.
    pub fn salt(&self) -> String {
        self.synced.with_untracked(|s| s.kdf.salt.clone())
    }

    /// Opened in the gate: loads the newest state if it came from the copy on
    /// this device, then saves once if the file lacks something, e.g. this
    /// person in the list of members.
    pub(crate) fn start(self, from_copy: bool, offline: bool) {
        // Another profile picture belongs into the list of members, too.
        let pictures = crate::pictures::changes();
        Effect::new(move |before: Option<u32>| {
            let now = pictures.get();
            if before.is_some_and(|before| before != now) {
                spawn_local(async move {
                    let member = own_member().await;
                    if self.member.try_set_value(member).is_none() {
                        self.save().await;
                    }
                });
            }
            now
        });
        spawn_local(async move {
            if from_copy {
                self.load_latest().await;
            }
            let member = own_member().await;
            if self.synced.try_with_untracked(|_| ()).is_none() {
                return; // closed meanwhile
            }
            self.member.set_value(member);
            let reached = !offline
                && self.offline.try_get_untracked() == Some(false)
                && self.error.try_with_untracked(Option::is_none) == Some(true);
            if reached {
                self.save().await;
            }
        });
    }

    async fn save(self) {
        self.note_edit();
        let Some(document) = self.draft.try_get_untracked() else { return };
        let Ok(valid) = document.check() else { return };
        let name = self.name.get_untracked().trim().to_owned();
        let base = self.synced.get_untracked();
        let joining = self.missing_member(&base).and_then(|_| self.member.get_value());
        // Unchanged, but the file has the name in plain text or lacks this person: save once.
        let unchanged = document == base.document && name == base.name && !base.has_plain_name && joining.is_none();
        if self.busy.get_value() || unchanged {
            return;
        }
        self.busy.set_value(true);
        self.saving.set(true);
        let store = self.store.get_value();
        let space = self.space.get_value();
        let edit = self.edit.get_value();
        note_editor(&edit.editor);
        let saved =
            save_space_with(&*store, &WebCrypto, &space, &base, &name, valid, joining.as_ref(), &edit, &now_iso())
                .await;
        if self.is_closed() {
            return;
        }
        match saved {
            Ok(result) => {
                self.synced.set(result.synced.clone());
                self.note_edit();
                // A rename typed while saving stays; otherwise take the saved name (maybe from another device).
                let current_name = self.name.get_untracked();
                let next_name = if current_name.trim() == name { result.synced.name.clone() } else { current_name };
                // Keep edits made while saving: merge them onto what was saved.
                let current = self.draft.get_untracked();
                let next = if current == document {
                    result.synced.document.clone()
                } else {
                    D::merge(&document, &current, &result.synced.document)
                };
                self.show(next, next_name);
                self.error.set(None);
                self.offline.set(false);
                if result.merged {
                    self.notice.set(Some(Notice::Merged));
                }
            }
            Err(error) => self.recover(error).await,
        }
        self.busy.set_value(false);
        self.saving.set(false);
    }

    /// Waits for a save or load under way and sends what is not saved yet.
    /// Then nothing else reads or writes until `busy` is false again.
    async fn settle(self) -> Result<(), Error> {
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
                tr("Es gibt gerade keine Verbindung.", "There is no connection at the moment.").into()
            } else {
                self.error
                    .get_untracked()
                    .unwrap_or_else(|| tr("Versuche es gleich nochmals.", "Try again in a moment.").into())
            };
            return Err(Error::Other(trf!(
                "Deine letzten Änderungen sind noch nicht gespeichert. {reason}",
                "Your last changes are not saved yet. {reason}"
            )));
        }
        self.busy.set_value(true);
        Ok(())
    }

    /// Takes `me` out of the space, after sending what is not saved yet. The
    /// editor does nothing any more then: it is about to be closed.
    pub async fn leave(self, me: &Member) -> Result<(), Error> {
        self.settle().await?;
        let (store, space) = (self.store.get_value(), self.space.get_value());
        let revision = self.synced.with_untracked(|s| s.revision);
        let result = leave_space::<_, D>(&*store, &WebCrypto, &space, revision, me, &now_iso()).await;
        if result.is_err() {
            self.busy.try_set_value(false);
        }
        result
    }

    /// Changes who is in the space or invited, after sending what is not saved yet.
    pub async fn change_people(self, change: impl Fn(&mut Vec<Member>, &mut Vec<Invited>)) -> Result<(), Error> {
        self.settle().await?;
        let (store, space) = (self.store.get_value(), self.space.get_value());
        let revision = self.synced.with_untracked(|s| s.revision);
        let result = change_people::<_, D>(&*store, &WebCrypto, &space, revision, &now_iso(), |members, invited| {
            change(members, invited);
            Ok(())
        })
        .await;
        let result = result.map(|latest| self.take(latest));
        self.busy.try_set_value(false);
        result
    }

    /// Runs `work`, which gives the space a new key (see `rekey_space`), after
    /// sending what is not saved yet; it gets the space and the revision seen.
    /// What is saved from then on uses the new key. The space's name.
    pub async fn with_repository(
        self,
        work: impl AsyncFnOnce(Space<CryptoKey>, u64) -> Result<(Space<CryptoKey>, Synced<D>), Error>,
    ) -> Result<String, Error> {
        self.settle().await?;
        let revision = self.synced.with_untracked(|s| s.revision);
        let result = work(self.space.get_value(), revision).await.map(|(space, synced)| {
            let name = synced.name.clone();
            self.space.try_set_value(space);
            self.take(synced);
            name
        });
        self.busy.try_set_value(false);
        result
    }

    /// Shows `latest` from the repository; edits not saved yet stay on top.
    fn take(self, latest: Synced<D>) {
        let Some(before) = self.synced.try_get_untracked() else { return };
        self.note_edit();
        let (draft, name) = (self.draft.get_untracked(), self.name.get_untracked());
        let next = if draft == before.document {
            latest.document.clone()
        } else {
            self.edit.with_value(|e| merge_edits(&before.document, &draft, &e.at, &latest))
        };
        let next_name = if name.trim() == before.name { latest.name.clone() } else { name };
        self.show(next, next_name);
        self.synced.set(latest);
    }

    /// The file does not open any more: someone in the space gave it a new
    /// key. If this person got it, the editor goes on with it.
    async fn adopt_new_key(self) -> Result<(), Error> {
        let (store, id) = (self.store.get_value(), self.space.with_value(|s| s.id.clone()));
        let current = self.synced.get_untracked();
        let (file, sha) = read_space_file::<D>(&*store, &id).await?.ok_or(Error::MissingSpace)?;
        let salt = file.kdf.salt.clone();
        if salt == current.kdf.salt {
            return Err(Error::Decryption);
        }
        // Another device of this person may have taken it already.
        reload().await?;
        let mut found = key_from_account(&id).await.filter(|k| k.salt == salt);
        if found.is_none() {
            found = renewed_key(&id, &salt, &current.members).await?;
        }
        let Some(found) = found else {
            return Err(Error::Other(
                tr("Jemand, der dabei ist, hat den Schlüssel erneuert, und du hast den neuen nicht bekommen. Lade die \
                 Seite neu für mehr dazu.", "A member has renewed the key, and you did not receive the new one. Reload the page to find out more.")
                    .into(),
            ));
        };
        let space = Space { id, key: found.key };
        let latest = open_space_file::<_, D>(&WebCrypto, &space, &file, &sha, current.revision).await?;
        self.space.try_set_value(space);
        self.take(latest);
        Ok(())
    }

    /// What to do about a failed save or load.
    async fn recover(self, error: Error) {
        let error = match error {
            Error::Decryption => match self.adopt_new_key().await {
                Ok(()) => {
                    self.error.try_set(None);
                    self.offline.try_set(false);
                    return;
                }
                Err(error) => error,
            },
            error => error,
        };
        self.failed(error);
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
        if self.is_closed() {
            return;
        }
        match result.and_then(|latest| latest.ok_or(Error::MissingSpace)) {
            Ok(latest) => {
                if latest.sha != current.sha && unchanged() {
                    let elsewhere = changed_elsewhere(&current, &latest, is_own_editor);
                    self.show(latest.document.clone(), latest.name.clone());
                    self.synced.set(latest);
                    if elsewhere {
                        self.notice.set(Some(Notice::ChangedElsewhere));
                    }
                }
                self.error.set(None);
                self.offline.set(false);
            }
            Err(error) => self.recover(error).await,
        }
        self.busy.set_value(false);
    }

    /// No connection is not an error: the edits wait on this device.
    fn failed(self, error: Error) {
        if error == Error::Offline {
            self.offline.try_set(true);
            self.error.try_set(None);
        } else {
            self.offline.try_set(false);
            self.error.try_set(Some(error.to_string()));
        }
    }
}
