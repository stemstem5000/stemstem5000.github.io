//! Sorting a list by dragging, with a finger or the mouse: each entry has a
//! handle ([`DragHandle`]), the entries make room while it moves, and the list
//! changes once, on letting go. With the keyboard the arrow keys do it.
//!
//! The entries are the children of one element that have the attribute
//! `data-sortable`, below each other. While dragging, that element has the
//! class `sorting`, so tall entries can shrink (CSS), and the page scrolls when
//! the pointer is near its edges.

use spaces_core::lang::tr;
use spaces_core::trf;
use std::cell::RefCell;
use std::time::Duration;

use leptos::prelude::*;
use wasm_bindgen::JsCast;
use web_sys::{Element, HtmlElement, PointerEvent};

use crate::browser::window;

/// How close to the edge of the window the page starts to scroll, and how far per step.
const EDGE: f64 = 100.0;
const SCROLL_STEP: f64 = 9.0;

/// Where an entry of the list was when dragging began, on the page.
struct Place {
    element: HtmlElement,
    top: f64,
    height: f64,
}

struct Drag {
    list: Element,
    entries: Vec<Place>,
    from: usize,
    to: usize,
    pointer_id: i32,
    /// Where the pointer took hold, on the page.
    start: f64,
    /// The pointer now, in the window.
    pointer: f64,
    scrolling: Option<IntervalHandle>,
}

thread_local! {
    /// Only one entry moves at a time.
    static DRAG: RefCell<Option<Drag>> = const { RefCell::new(None) };
}

fn scroll_y() -> f64 {
    window().scroll_y().unwrap_or(0.0)
}

fn entries_of(list: &Element) -> Vec<HtmlElement> {
    let mut found = Vec::new();
    let mut next = list.first_element_child();
    while let Some(element) = next {
        next = element.next_element_sibling();
        if element.has_attribute("data-sortable") {
            found.extend(element.dyn_into::<HtmlElement>().ok());
        }
    }
    found
}

/// The place of the entry `from` once it moved by `offset`: another entry gives
/// way as soon as the moving one covers half of it. `places` are tops and heights.
fn target(places: &[(f64, f64)], from: usize, offset: f64) -> usize {
    let (top, height) = places[from];
    let (top, bottom) = (top + offset, top + height + offset);
    let middle = |(top, height): &(f64, f64)| top + height / 2.0;
    let above = places[..from].iter().filter(|p| middle(p) < top).count();
    above + places[from + 1..].iter().filter(|p| middle(p) < bottom).count()
}

impl Drag {
    fn begin(handle: &Element, ev: &PointerEvent) -> Option<Self> {
        let entry = handle.closest("[data-sortable]").ok()??;
        let list = entry.parent_element()?;
        let held = f64::from(ev.client_y()) - handle.get_bounding_client_rect().top();
        let _ = list.class_list().add_1("sorting");
        // Entries above may have shrunk: the handle comes back under the pointer.
        let moved = handle.get_bounding_client_rect().top() + held - f64::from(ev.client_y());
        window().scroll_by_with_x_and_y(0.0, moved);
        let elements = entries_of(&list);
        let from = elements.iter().position(|e| **e == entry)?;
        let entries = elements
            .into_iter()
            .map(|element| {
                let rect = element.get_bounding_client_rect();
                Place { top: rect.top() + scroll_y(), height: rect.height(), element }
            })
            .collect();
        let _ = entry.class_list().add_1("dragged");
        let start = handle.get_bounding_client_rect().top() + scroll_y() + held;
        let pointer = f64::from(ev.client_y());
        Some(Self { list, entries, from, to: from, pointer_id: ev.pointer_id(), start, pointer, scrolling: None })
    }

    /// Moves the entry to the pointer and the others out of its way.
    fn show(&mut self) {
        let offset = self.pointer + scroll_y() - self.start;
        let own = &self.entries[self.from];
        let places: Vec<_> = self.entries.iter().map(|e| (e.top, e.height)).collect();
        self.to = target(&places, self.from, offset);
        // What the others give way: the entry with the gap to its neighbour.
        let room = match self.entries.get(self.from + 1) {
            Some(next) => next.top - own.top,
            None => self.from.checked_sub(1).map_or(0.0, |i| own.top + own.height - places[i].0 - places[i].1),
        };
        for (i, entry) in self.entries.iter().enumerate() {
            let by = if i == self.from {
                offset
            } else if self.from < i && i <= self.to {
                -room
            } else if self.to <= i && i < self.from {
                room
            } else {
                0.0
            };
            let _ = entry.element.style().set_property("transform", &format!("translateY({by}px)"));
        }
    }

    fn scroll_at_edge(&mut self) {
        let height = window().inner_height().ok().and_then(|h| h.as_f64()).unwrap_or(0.0);
        let by = if self.pointer < EDGE {
            -SCROLL_STEP
        } else if self.pointer > height - EDGE {
            SCROLL_STEP
        } else {
            return;
        };
        window().scroll_by_with_x_and_y(0.0, by);
        self.show();
    }

    /// Everything as it was; returns by how many places the entry should move.
    fn end(self) -> isize {
        if let Some(scrolling) = self.scrolling {
            scrolling.clear();
        }
        for entry in &self.entries {
            let _ = entry.element.style().remove_property("transform");
            let _ = entry.element.class_list().remove_1("dragged");
        }
        let _ = self.list.class_list().remove_1("sorting");
        self.to as isize - self.from as isize
    }
}

fn with_drag(ev: &PointerEvent, run: impl FnOnce(&mut Drag)) {
    DRAG.with_borrow_mut(|drag| {
        if let Some(drag) = drag.as_mut().filter(|d| d.pointer_id == ev.pointer_id()) {
            run(drag);
        }
    });
}

fn finish() -> Option<isize> {
    DRAG.take().map(Drag::end)
}

/// The handle of one entry. `on_move` gets by how many places it should move,
/// negative for up.
#[component]
pub fn DragHandle(
    /// What it moves, e.g. «Miete».
    #[prop(into)]
    name: Signal<String>,
    /// The entry's place in the list, from 0, and how many there are.
    #[prop(into)]
    place: Signal<(usize, usize)>,
    #[prop(into)] on_move: Callback<isize>,
) -> impl IntoView {
    let handle = NodeRef::<leptos::html::Button>::new();
    let dragging = StoredValue::new(false);
    // The entry is gone, e.g. removed on another device.
    on_cleanup(move || {
        if dragging.try_get_value() == Some(true) {
            finish();
        }
    });
    let keep_in_view = move || {
        // After the list has its new order: moving an element takes the focus away.
        set_timeout(
            move || {
                if let Some(button) = handle.try_get_untracked().flatten() {
                    let _ = button.focus();
                }
            },
            Duration::ZERO,
        );
    };
    let down = move |ev: PointerEvent| {
        let Some(button) = handle.get_untracked() else { return };
        if ev.button() != 0 || !ev.is_primary() || DRAG.with_borrow(Option::is_some) {
            return;
        }
        ev.prevent_default();
        let _ = button.set_pointer_capture(ev.pointer_id());
        let Some(mut drag) = Drag::begin(&button, &ev) else { return };
        drag.scrolling = set_interval_with_handle(
            || {
                DRAG.with_borrow_mut(|drag| {
                    if let Some(drag) = drag {
                        drag.scroll_at_edge()
                    }
                })
            },
            Duration::from_millis(16),
        )
        .ok();
        dragging.set_value(true);
        DRAG.set(Some(drag));
    };
    let moved = move |ev: PointerEvent| {
        with_drag(&ev, |drag| {
            drag.pointer = f64::from(ev.client_y());
            drag.show();
        });
    };
    let up = move |_: PointerEvent| {
        if !dragging.get_value() {
            return;
        }
        dragging.set_value(false);
        if let Some(by) = finish().filter(|by| *by != 0) {
            on_move.run(by);
        }
        // Tall entries are back at their size: the moved one stays in sight.
        set_timeout(
            move || {
                if let Some(entry) =
                    handle.try_get_untracked().flatten().and_then(|b| b.closest("[data-sortable]").ok()?)
                {
                    let rect = entry.get_bounding_client_rect();
                    let height = window().inner_height().ok().and_then(|h| h.as_f64()).unwrap_or(0.0);
                    if rect.top() < EDGE || rect.top() > height - 2.0 * EDGE {
                        window().scroll_by_with_x_and_y(0.0, rect.top() - height / 3.0);
                    }
                }
            },
            Duration::ZERO,
        );
    };
    let cancel = move |_: PointerEvent| {
        if dragging.get_value() {
            dragging.set_value(false);
            finish();
        }
    };
    let key = move |ev: leptos::ev::KeyboardEvent| {
        if ev.key() == "Escape" && dragging.get_value() {
            dragging.set_value(false);
            finish();
            return;
        }
        let (index, count) = place.get_untracked();
        let by = match ev.key().as_str() {
            "ArrowUp" if index > 0 => -1,
            "ArrowDown" if index + 1 < count => 1,
            _ => return,
        };
        ev.prevent_default();
        if !dragging.get_value() {
            on_move.run(by);
            keep_in_view();
        }
    };
    let label = move || {
        let (index, count) = place.get();
        trf!(
            "{} verschieben, {} von {count}. Mit den Pfeiltasten nach oben oder unten",
            "Move {}, {} of {count}. Up or down with the arrow keys",
            name.get(),
            index + 1
        )
    };
    view! {
        <button type="button" class="button button--ghost button--icon drag-handle" node_ref=handle
            hidden=move || place.get().1 < 2 aria-label=label title=tr("Ziehen zum Verschieben", "Drag to move")
            on:pointerdown=down on:pointermove=moved on:pointerup=up on:pointercancel=cancel on:keydown=key>
            <svg viewBox="0 0 16 16" width="16" height="16" fill="currentColor" aria-hidden="true">
                <circle cx="5.5" cy="3" r="1.4" /><circle cx="10.5" cy="3" r="1.4" />
                <circle cx="5.5" cy="8" r="1.4" /><circle cx="10.5" cy="8" r="1.4" />
                <circle cx="5.5" cy="13" r="1.4" /><circle cx="10.5" cy="13" r="1.4" />
            </svg>
        </button>
    }
}

#[cfg(test)]
mod tests {
    use super::target;

    #[test]
    fn others_give_way_once_half_covered() {
        // 40 high with a gap of 10, the last one tall.
        let places = [(0.0, 40.0), (50.0, 40.0), (100.0, 40.0), (150.0, 200.0)];
        let to = |from, offset| target(&places, from, offset);
        assert_eq!([to(0, 0.0), to(0, 29.0), to(0, 31.0), to(0, 81.0)], [0, 0, 1, 2]);
        assert_eq!([to(2, -29.0), to(2, -31.0), to(2, -81.0), to(2, -500.0)], [2, 1, 0, 0]);
        assert_eq!([to(1, 0.0), to(2, 100.0), to(2, 111.0), to(3, 0.0)], [1, 2, 3, 3]);
    }
}
