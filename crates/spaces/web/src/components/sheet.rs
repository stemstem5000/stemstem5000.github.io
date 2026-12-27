//! A window over the page, for what is long and rarely looked at.

use leptos::html;
use leptos::prelude::*;
use spaces_core::lang::tr;
use wasm_bindgen::JsCast;

/// Shows `content` in a window while `open` is set, and builds it only then. «Schliessen»,
/// Escape or a tap beside it closes it.
pub fn sheet(open: RwSignal<bool>, title: &'static str, content: impl Into<ViewFn>) -> impl IntoView {
    let content = content.into();
    move || {
        let content = content.clone();
        open.get().then(|| view! { <Sheet open title>{content.run()}</Sheet> })
    }
}

#[component]
fn Sheet(open: RwSignal<bool>, title: &'static str, children: Children) -> impl IntoView {
    let dialog = NodeRef::<html::Dialog>::new();
    Effect::new(move |_| {
        if let Some(dialog) = dialog.get()
            && !dialog.open()
        {
            let _ = dialog.show_modal();
            // Not the first button, which would show a focus ring.
            let _ = dialog.focus();
            // Opening scrolled down to that button if the text is long.
            dialog.set_scroll_top(0);
        }
    });
    view! {
        <dialog node_ref=dialog class="sheet" tabindex="-1" aria-label=title
            on:close=move |_| open.set(false)
            on:click=move |ev| {
                let target = ev.target().and_then(|t| t.dyn_into::<web_sys::Element>().ok());
                if target.is_some_and(|t| t.class_list().contains("sheet")) { open.set(false); }
            }>
            <div class="sheet__content">
                <h2>{title}</h2>
                {children()}
                <div class="sheet__actions">
                    <button type="button" class="button button--primary" on:click=move |_| open.set(false)>{tr("Schliessen", "Close")}</button>
                </div>
            </div>
        </dialog>
    }
}
