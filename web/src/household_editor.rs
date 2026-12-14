//! One household's plan, shared by several devices: edits are saved
//! automatically, changes from other devices are picked up regularly and
//! merged if both sides changed something at the same time.

use std::rc::Rc;
use std::time::Duration;

use leptos::prelude::*;
use leptos::task::spawn_local;
use mahlzeiten_core::storage::Error;
use mahlzeiten_core::storage::household::{Household, Synced, load_household, save_household};
use mahlzeiten_core::{MealPlan, ValidationResult, merge_plans, validate_meal_plan};
use web_sys::CryptoKey;

use crate::browser::{is_visible, now_iso, set_unsaved_work};
use crate::device::store_seen_revision;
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

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SyncStatus {
    Saved,
    Pending,
    Saving,
    Invalid,
    Error,
}

#[derive(Clone, Copy)]
pub struct HouseholdEditor {
    pub synced: RwSignal<Synced>,
    pub draft: RwSignal<MealPlan>,
    pub validation: Memo<ValidationResult>,
    pub status: Memo<SyncStatus>,
    pub error: RwSignal<Option<String>>,
    pub notice: RwSignal<Option<String>>,
    saving: RwSignal<bool>,
    /// A finished step is waiting to be saved.
    step_done: RwSignal<bool>,
    busy: StoredValue<bool>,
    pub store: StoredValue<Rc<Store>, LocalStorage>,
    pub household: StoredValue<Household<CryptoKey>, LocalStorage>,
}

impl HouseholdEditor {
    pub fn new(store: Rc<Store>, household: Household<CryptoKey>, initial: Synced) -> Self {
        let draft = RwSignal::new(initial.plan.clone());
        let synced = RwSignal::new(initial);
        let saving = RwSignal::new(false);
        let error = RwSignal::new(None::<String>);
        let validation = Memo::new(move |_| draft.with(validate_meal_plan));
        let dirty = Memo::new(move |_| draft.with(|d| synced.with(|s| *d != s.plan)));
        let status = Memo::new(move |_| {
            if saving.get() {
                SyncStatus::Saving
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
        let editor = HouseholdEditor {
            synced,
            draft,
            validation,
            status,
            error,
            notice: RwSignal::new(None),
            saving,
            step_done: RwSignal::new(false),
            busy: StoredValue::new(false),
            store: StoredValue::new_local(store),
            household: StoredValue::new_local(household),
        };

        // Remember the newest revision seen, so an older file is noticed later, also after a restart.
        Effect::new(move |_| {
            let id = editor.household.with_value(|h| h.id.clone());
            synced.with(|s| store_seen_revision(&id, &s.kdf.salt, s.revision));
        });

        // Save automatically: soon after a finished step, otherwise once the edits have rested a while.
        Effect::new(move |_| {
            draft.track();
            if !dirty.get() || validation.with(Result::is_err) || saving.get() {
                return;
            }
            let delay = if error.with(Option::is_some) {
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
        on_cleanup(move || {
            visibility.remove();
            focus.remove();
            page_hide.remove();
        });

        Effect::new(move |_| set_unsaved_work(dirty.get()));
        on_cleanup(|| set_unsaved_work(false));
        editor
    }

    /// A step is finished (dialog closed, click in the plan): save soon instead of waiting.
    pub fn step_done(&self) {
        self.step_done.set(true);
    }

    /// Makes an older version the current plan; it is saved right after.
    pub fn replace(&self, plan: MealPlan) {
        self.draft.set(plan);
        self.step_done.set(true);
    }

    pub fn save_now(&self) {
        let editor = *self;
        spawn_local(async move { editor.save().await });
    }

    pub fn refresh(&self) {
        let editor = *self;
        spawn_local(async move { editor.load_latest().await });
    }

    async fn save(self) {
        let Some(plan) = self.draft.try_get_untracked() else { return };
        let Ok(valid) = validate_meal_plan(&plan) else { return };
        let base = self.synced.get_untracked();
        if self.busy.get_value() || plan == base.plan {
            return;
        }
        self.busy.set_value(true);
        self.saving.set(true);
        let store = self.store.get_value();
        let household = self.household.get_value();
        match save_household(&*store, &WebCrypto, &household, &base, valid, &now_iso()).await {
            Ok(result) => {
                self.synced.set(result.synced.clone());
                self.step_done.set(false);
                // Keep edits made while saving: merge them onto what was saved.
                self.draft.update(|current| {
                    *current = if *current == plan {
                        result.synced.plan.clone()
                    } else {
                        merge_plans(&plan, current, &result.synced.plan)
                    };
                });
                self.error.set(None);
                if result.merged {
                    self.notice
                        .set(Some("Änderungen von einem anderen Gerät wurden mit deinen zusammengeführt.".into()));
                }
            }
            Err(error) => self.error.set(Some(error.to_string())),
        }
        self.busy.set_value(false);
        self.saving.set(false);
    }

    /// Loads changes made elsewhere, unless there is unsaved work (which is merged when it is saved).
    async fn load_latest(self) {
        let unchanged = || self.draft.with_untracked(|d| self.synced.with_untracked(|s| *d == s.plan));
        if self.busy.try_get_value() != Some(false) || !unchanged() {
            return;
        }
        self.busy.set_value(true);
        let store = self.store.get_value();
        let household = self.household.get_value();
        let current = self.synced.get_untracked();
        // Rejects a file older than the one this device has: someone wrote an old version back.
        let result = load_household(&*store, &WebCrypto, &household, current.revision).await;
        match result.and_then(|latest| latest.ok_or(Error::MissingHousehold)) {
            Ok(latest) => {
                if latest.sha != current.sha && unchanged() {
                    self.draft.set(latest.plan.clone());
                    self.synced.set(latest);
                    self.notice
                        .set(Some("Der Plan wurde auf einem anderen Gerät geändert und ist jetzt aktuell.".into()));
                }
                self.error.set(None);
            }
            Err(error) => self.error.set(Some(error.to_string())),
        }
        self.busy.set_value(false);
    }
}
