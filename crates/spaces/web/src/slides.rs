//! Views side by side to swipe through (`.slides`, one `.slide` per view), which go
//! together with a row of tabs: swiping chooses a view, a chosen tab scrolls to it.

use leptos::html::Div;
use leptos::prelude::*;
use wasm_bindgen::JsCast;
use wasm_bindgen::closure::Closure;
use web_sys::{Element, HtmlElement, ResizeObserver, ScrollBehavior, ScrollToOptions};

/// How long the slides stand still before their height follows the one shown.
const SETTLED_MS: u64 = 120;

/// Keeps the `count` slides in `slides` (each `width` wide) and the chosen one `active`
/// together. Returns the handler for the scroll event of `slides`.
pub fn follow_slides(
    active: RwSignal<usize>,
    count: usize,
    slides: NodeRef<Div>,
    width: Signal<f64>,
) -> impl Fn(leptos::ev::Event) + Copy {
    // The slide being scrolled to: on the way there, the slides passed are not chosen.
    let target = StoredValue::new(None::<usize>);
    // Starts at the chosen slide, and stays there when the width changes.
    Effect::new(move |_| {
        width.track();
        if let Some(slides) = slides.get() {
            slides.set_scroll_left(active.get_untracked() as i32 * slides.client_width());
        }
    });
    let on_scroll = move |_: leptos::ev::Event| {
        let Some(slides) = slides.get_untracked() else { return };
        let slide_width = f64::from(slides.client_width());
        // While the width changes, the position still belongs to the old one.
        if slide_width <= 0.0 || (slide_width - width.get_untracked()).abs() > 1.0 {
            return;
        }
        let shown = (f64::from(slides.scroll_left()) / slide_width).round().max(0.0) as usize;
        match target.get_value() {
            Some(t) if t != shown => return,
            Some(_) => target.set_value(None),
            None => {}
        }
        if shown < count && shown != active.get_untracked() {
            active.set(shown);
        }
    };
    let show = move |index: usize| {
        if let Some(slides) = slides.get_untracked() {
            let options = ScrollToOptions::new();
            options.set_left(index as f64 * f64::from(slides.client_width()));
            let still =
                window().match_media("(prefers-reduced-motion: reduce)").ok().flatten().is_some_and(|q| q.matches());
            options.set_behavior(if still { ScrollBehavior::Auto } else { ScrollBehavior::Smooth });
            slides.scroll_to_with_scroll_to_options(&options);
        }
    };

    // A slide chosen by its tab: scroll to it. Not at the start, the effect above places it.
    Effect::new(move |previous: Option<()>| {
        let index = active.get();
        if previous.is_none() {
            return;
        }
        let Some(element) = slides.get_untracked() else { return };
        let slide_width = f64::from(element.client_width());
        let shown =
            if slide_width > 0.0 { (f64::from(element.scroll_left()) / slide_width).round() as usize } else { index };
        if shown != index {
            target.set_value(Some(index));
            show(index);
        }
    });

    on_scroll
}

/// `count` views of different heights to swipe through. The row is as high as the view
/// shown; it changes its height only once the slides stand still, so the swipe is not disturbed.
#[component]
pub fn Slides(active: RwSignal<usize>, count: usize, slide: impl Fn(usize) -> AnyView + 'static) -> impl IntoView {
    let row = NodeRef::<Div>::new();
    let width = RwSignal::new(0.0);
    let follow = follow_slides(active, count, row, width.into());
    let fit = move || {
        let Some(row) = row.try_get_untracked().flatten() else { return };
        let shown = active.get_untracked() as u32;
        let height = row.children().item(shown).map_or(0, |s| s.unchecked_into::<HtmlElement>().offset_height());
        if height > 0 {
            let _ = HtmlElement::style(&row).set_property("height", &format!("{height}px"));
        }
    };
    let waiting = StoredValue::new(None::<TimeoutHandle>);
    let stop_waiting = move || {
        if let Some(handle) = waiting.try_update_value(Option::take).flatten() {
            handle.clear();
        }
    };
    let fit_when_settled = move || {
        stop_waiting();
        let handle = set_timeout_with_handle(fit, std::time::Duration::from_millis(SETTLED_MS)).ok();
        waiting.set_value(handle);
    };
    Effect::new(move |_| {
        active.track();
        fit_when_settled();
    });

    // The width of the row and the height of what is in the slides.
    let observer = StoredValue::new_local(None::<(ResizeObserver, Closure<dyn Fn()>)>);
    Effect::new(move |_| {
        let Some(element) = row.get() else { return };
        width.set(f64::from(element.client_width()));
        let callback = Closure::<dyn Fn()>::new(move || {
            if let Some(row) = row.try_get_untracked().flatten() {
                let now = f64::from(row.client_width());
                if width.try_get_untracked().is_some_and(|before| before != now) {
                    width.set(now);
                }
                fit_when_settled();
            }
        });
        if let Ok(resize) = ResizeObserver::new(callback.as_ref().unchecked_ref()) {
            resize.observe(&element);
            let slides = element.children();
            for slide in (0..slides.length()).filter_map(|i| slides.item(i)) {
                resize.observe(slide.unchecked_ref::<Element>());
            }
            observer.set_value(Some((resize, callback)));
        }
    });
    on_cleanup(move || {
        stop_waiting();
        observer.try_update_value(|stored| {
            if let Some((resize, _)) = stored.take() {
                resize.disconnect();
            }
        });
    });

    let on_scroll = move |ev| {
        follow(ev);
        fit_when_settled();
    };
    view! {
        <div class="slides slides--fit" node_ref=row on:scroll=on_scroll>
            {(0..count).map(|i| view! { <div class="slide">{slide(i)}</div> }).collect_view()}
        </div>
    }
}
