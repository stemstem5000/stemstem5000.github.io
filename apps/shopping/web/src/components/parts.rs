//! Small building blocks: a dialog and its close button, and choosing the shop.

use leptos::prelude::*;
use spaces_core::lang::tr;
pub use take_over::parts::{CloseButton, Modal};

use crate::list_ctx::use_list;

/// Where this device is shopping; nothing as long as the list has no shops to choose from.
#[component]
pub fn ShopChoice(
    /// What it is called when no shop is chosen.
    all: &'static str,
    /// Also those without departments, e.g. the pharmacy.
    with_special: bool,
) -> impl IntoView {
    let ctx = use_list();
    let shops = Memo::new(move |_| {
        ctx.list.with(|l| l.shops.iter().filter(|s| with_special || !s.special).cloned().collect::<Vec<_>>())
    });
    let chip = move |id: Option<String>, name: String| {
        let of_this = id.clone();
        // A shop that is not offered here counts as none.
        let is_active = Memo::new(move |_| {
            let shop = ctx.shop().filter(|id| shops.with(|l| l.iter().any(|s| s.id == *id)));
            shop == of_this
        });
        view! {
            <button type="button" class="chip" class:chip--active=move || is_active.get()
                aria-pressed=move || is_active.get().to_string() on:click=move |_| ctx.choose_shop(id.clone())>{name}</button>
        }
    };
    move || {
        let shops = shops.get();
        (!shops.is_empty()).then(|| {
            view! {
                <div class="chips shop-choice" role="group" aria-label=tr("Laden", "Shop")>
                    <span class="chips__label">{tr("Laden", "Shop")}</span>
                    {chip(None, all.to_owned())}
                    {shops.into_iter().map(|s| chip(Some(s.id), s.name)).collect_view()}
                </div>
            }
        })
    }
}
