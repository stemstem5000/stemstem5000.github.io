//! Small building blocks: a dialog and its close button.

use leptos::html;
use leptos::prelude::*;
use wasm_bindgen::JsCast;

/// A modal dialog: Escape or a click beside it closes it.
#[component]
pub fn Modal(#[prop(into)] label: String, #[prop(into)] on_close: Callback<()>, children: Children) -> impl IntoView {
    let dialog = NodeRef::<html::Dialog>::new();
    Effect::new(move |_| {
        if let Some(dialog) = dialog.get()
            && !dialog.open()
        {
            let _ = dialog.show_modal();
            // Not the first button, which would show a focus ring.
            let _ = dialog.focus();
        }
    });
    view! {
        <dialog node_ref=dialog class="modal" tabindex="-1" aria-label=label
            on:cancel=move |ev: web_sys::Event| { ev.prevent_default(); on_close.run(()); }
            on:click=move |ev| {
                let target = ev.target().and_then(|t| t.dyn_into::<web_sys::Element>().ok());
                if target.is_some_and(|t| t.class_list().contains("modal")) { on_close.run(()); }
            }>
            <div class="modal__content">{children()}</div>
        </dialog>
    }
}

/// The ✕ in the upper right corner of a dialog.
#[component]
pub fn CloseButton(label: &'static str, #[prop(into)] on_close: Callback<()>) -> impl IntoView {
    view! {
        <button type="button" class="modal__close" aria-label=label
            on:click=move |_| on_close.run(())>"✕"</button>
    }
}
