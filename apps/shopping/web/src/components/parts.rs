//! Small building blocks: a dialog and its close button, and choosing the shop.

use leptos::html;
use leptos::prelude::*;
use wasm_bindgen::JsCast;

use crate::list_ctx::use_list;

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

/// The shop whose order counts on this device; nothing as long as the list has no shops.
#[component]
pub fn ShopChoice() -> impl IntoView {
    let ctx = use_list();
    let shops = Memo::new(move |_| ctx.list.with(|l| l.shops.clone()));
    let chip = move |id: Option<String>, name: String| {
        let of_this = id.clone();
        let is_active = Memo::new(move |_| ctx.shop() == of_this);
        view! {
            <button type="button" class="chip" class:chip--active=move || is_active.get()
                aria-pressed=move || is_active.get().to_string() on:click=move |_| ctx.choose_shop(id.clone())>{name}</button>
        }
    };
    move || {
        let shops = shops.get();
        (!shops.is_empty()).then(|| {
            view! {
                <div class="chips shop-choice" role="group" aria-label="Reihenfolge nach Laden">
                    <span class="chips__label">"Laden"</span>
                    {shops.into_iter().map(|s| chip(Some(s.id), s.name)).collect_view()}
                    {chip(None, "Üblich".into())}
                </div>
            }
        })
    }
}
