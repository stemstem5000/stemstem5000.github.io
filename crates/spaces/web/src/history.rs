//! Undo and redo for a document being edited.
//!
//! Every change of the document becomes a step; changes in quick succession
//! (typing in a field) become one step. Undoing a step takes back only what
//! that step changed: it is merged onto the current state, so changes from
//! other devices that came in since stay.

use std::time::Duration;

use leptos::prelude::*;

/// Changes closer together than this are one step, unless a step was finished
/// in between or there was a click or a move to another field.
const GROUP_WINDOW_MS: f64 = 1500.0;
/// The oldest steps are forgotten beyond this.
const MAX_STEPS: usize = 100;

/// `merge(base, mine, theirs)`: `theirs` with the changes from `base` to `mine` applied.
pub type Merge<T> = fn(&T, &T, &T) -> T;

struct Step<T> {
    before: T,
    after: T,
}

struct State<T> {
    /// The document as last seen.
    last: T,
    undo: Vec<Step<T>>,
    redo: Vec<Step<T>>,
    last_change: f64,
    /// The newest step is finished: the next change starts a new one.
    sealed: bool,
}

pub struct History<T: Send + Sync + 'static> {
    doc: RwSignal<T>,
    state: StoredValue<State<T>>,
    /// How many steps can be undone and redone.
    counts: RwSignal<(usize, usize)>,
    merge: Merge<T>,
}

impl<T: Send + Sync + 'static> Clone for History<T> {
    fn clone(&self) -> Self {
        *self
    }
}

impl<T: Send + Sync + 'static> Copy for History<T> {}

impl<T: Clone + PartialEq + Send + Sync + 'static> History<T> {
    /// Follows `doc` from now on. `merge` puts an undone step onto the current
    /// state; where nothing else changes the document, `keep_mine` will do.
    pub fn new(doc: RwSignal<T>, merge: Merge<T>) -> Self {
        let history = History {
            doc,
            state: StoredValue::new(State {
                last: doc.get_untracked(),
                undo: Vec::new(),
                redo: Vec::new(),
                last_change: 0.0,
                sealed: true,
            }),
            counts: RwSignal::new((0, 0)),
            merge,
        };
        Effect::new(move |_| {
            let current = doc.get();
            history.observe(current);
        });
        history
    }

    fn observe(self, current: T) {
        let now = js_sys::Date::now();
        let changed = self.state.try_update_value(|s| {
            if s.last == current {
                return false;
            }
            let extend = !s.sealed && now - s.last_change < GROUP_WINDOW_MS;
            match s.undo.last_mut() {
                Some(top) if extend => top.after = current.clone(),
                _ => {
                    s.undo.push(Step { before: s.last.clone(), after: current.clone() });
                    if s.undo.len() > MAX_STEPS {
                        s.undo.remove(0);
                    }
                }
            }
            // Typed and then deleted again: nothing left to undo.
            if s.undo.last().is_some_and(|top| top.before == top.after) {
                s.undo.pop();
            }
            s.redo.clear();
            s.last = current;
            s.last_change = now;
            s.sealed = false;
            true
        });
        if changed == Some(true) {
            self.publish();
        }
    }

    fn publish(self) {
        if let Some(counts) = self.state.try_with_value(|s| (s.undo.len(), s.redo.len())) {
            self.counts.try_set(counts);
        }
    }

    /// A step is finished (a click, a closed dialog): the next change is a new step.
    /// Sealed once the change that finished it has been seen.
    pub fn seal(self) {
        let seal = move || self.state.try_update_value(|s| s.sealed = true).unwrap_or(());
        if set_timeout_with_handle(seal, Duration::ZERO).is_err() {
            seal();
        }
    }

    /// The next change starts a new step, e.g. on a click or in another field.
    pub fn seal_now(self) {
        self.state.try_update_value(|s| s.sealed = true);
    }

    /// The document was changed from elsewhere (another device, a merge after
    /// saving): that is no step of this person to undo.
    pub fn rebase(self, document: &T) {
        self.state.update_value(|s| {
            s.last = document.clone();
            s.sealed = true;
        });
    }

    pub fn can_undo(self) -> bool {
        self.counts.with(|c| c.0 > 0)
    }

    pub fn can_redo(self) -> bool {
        self.counts.with(|c| c.1 > 0)
    }

    /// Takes back the newest step; true if there was one.
    pub fn undo(self) -> bool {
        self.apply(
            |s| s.undo.pop(),
            |s, step| s.redo.push(step),
            |m, step, current| m(&step.after, &step.before, current),
        )
    }

    /// Does the step undone last again; true if there was one.
    pub fn redo(self) -> bool {
        self.apply(
            |s| s.redo.pop(),
            |s, step| s.undo.push(step),
            |m, step, current| m(&step.before, &step.after, current),
        )
    }

    fn apply(
        self,
        take: impl FnOnce(&mut State<T>) -> Option<Step<T>>,
        put: impl FnOnce(&mut State<T>, Step<T>),
        result: impl FnOnce(Merge<T>, &Step<T>, &T) -> T,
    ) -> bool {
        let current = self.doc.get_untracked();
        let next = self
            .state
            .try_update_value(|s| {
                let step = take(s)?;
                let next = result(self.merge, &step, &current);
                put(s, step);
                s.last = next.clone();
                s.sealed = true;
                Some(next)
            })
            .flatten();
        let Some(next) = next else { return false };
        if next != current {
            self.doc.set(next);
        }
        self.publish();
        true
    }
}

/// For a document nothing else changes: an undone step simply comes back.
pub fn keep_mine<T: Clone>(_base: &T, mine: &T, _theirs: &T) -> T {
    mine.clone()
}

/// The two arrows for the header. `on_change` runs after an undo or redo
/// (e.g. to save soon). Cmd/Ctrl+Z and Cmd/Ctrl+Shift+Z do the same, outside
/// text fields (those have their own undo).
pub fn history_buttons<T: Clone + PartialEq + Send + Sync + 'static>(
    history: History<T>,
    on_change: Option<Callback<()>>,
) -> impl IntoView {
    let done = move |did: bool| {
        if let (true, Some(on_change)) = (did, on_change) {
            on_change.run(());
        }
    };
    let keys = window_event_listener(leptos::ev::keydown, move |ev| {
        if !(ev.meta_key() || ev.ctrl_key()) || ev.alt_key() || in_text_field(&ev) {
            return;
        }
        let key = ev.key().to_lowercase();
        let redo = (key == "z" && ev.shift_key()) || (key == "y" && !ev.shift_key());
        let undo = key == "z" && !ev.shift_key();
        if undo || redo {
            ev.prevent_default();
            done(if undo { history.undo() } else { history.redo() });
        }
    });
    // A click or another field starts a new step; typing in one field stays one.
    let pointer = window_event_listener_untyped("pointerdown", move |_| history.seal_now());
    let focus = window_event_listener_untyped("focusin", move |_| history.seal_now());
    on_cleanup(move || {
        keys.remove();
        pointer.remove();
        focus.remove();
    });
    view! {
        <span class="history" role="group" aria-label="Verlauf">
            <button type="button" class="history__button" title="Rückgängig" aria-label="Rückgängig"
                disabled=move || !history.can_undo() on:click=move |_| done(history.undo())>
                <svg viewBox="0 0 24 24" width="18" height="18" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
                    <path d="M9 14 4 9l5-5M4 9h10.5a5.5 5.5 0 0 1 0 11H11" />
                </svg>
            </button>
            <button type="button" class="history__button" title="Wiederholen" aria-label="Wiederholen"
                disabled=move || !history.can_redo() on:click=move |_| done(history.redo())>
                <svg viewBox="0 0 24 24" width="18" height="18" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
                    <path d="m15 14 5-5-5-5M20 9H9.5a5.5 5.5 0 0 0 0 11H13" />
                </svg>
            </button>
        </span>
    }
}

fn in_text_field(ev: &web_sys::KeyboardEvent) -> bool {
    use wasm_bindgen::JsCast;
    let Some(element) = ev.target().and_then(|t| t.dyn_into::<web_sys::Element>().ok()) else { return false };
    let tag = element.tag_name().to_lowercase();
    if tag == "textarea" || tag == "select" {
        return true;
    }
    if tag == "input" {
        let kind = element.get_attribute("type").unwrap_or_default().to_lowercase();
        return !matches!(kind.as_str(), "checkbox" | "radio" | "button" | "submit" | "range" | "file");
    }
    element.get_attribute("contenteditable").is_some_and(|v| v != "false")
}
