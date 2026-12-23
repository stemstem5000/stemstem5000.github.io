//! A dialog and its close button, the day and new ids.

use js_sys::Uint8Array;
use leptos::html;
use leptos::prelude::*;
use spaces_core::encoding::hex;
use spaces_web::browser::window;
use wasm_bindgen::JsCast;

/// The day on this device.
pub fn local_today() -> String {
    let now = js_sys::Date::new_0();
    format!("{:04}-{:02}-{:02}", now.get_full_year(), now.get_month() + 1, now.get_date())
}

/// A random id, so two devices adding something at the same time never pick the same one.
pub fn random_id() -> String {
    let bytes = Uint8Array::new_with_length(8);
    window().crypto().and_then(|c| c.get_random_values_with_array_buffer_view(&bytes)).expect("random numbers");
    hex(&bytes.to_vec())
}

/// A modal dialog: Escape or a click beside it closes it. It may lie inside
/// another one, which then stays open.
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
            on:cancel=move |ev: web_sys::Event| { ev.prevent_default(); ev.stop_propagation(); on_close.run(()); }
            on:click=move |ev| {
                ev.stop_propagation();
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
