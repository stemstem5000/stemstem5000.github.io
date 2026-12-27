//! Recipes as small cards, several in a row, or as large ones: one in a row on a
//! phone, and as many as fit on a wider screen. Large unless chosen otherwise in this browser.

use leptos::prelude::*;
use spaces_core::lang::tr;

use crate::browser::{load_setting, store_setting};
use crate::config::app;

/// Whether the cards are large, for all lists of a page (as a context).
#[derive(Clone, Copy)]
pub struct LargeCards(RwSignal<bool>);

fn key() -> String {
    app().key("large-cards")
}

impl LargeCards {
    /// As last chosen, large at first; for the lists below.
    pub fn provide() -> Self {
        let cards = Self(RwSignal::new(load_setting(&key()).as_deref() != Some("false")));
        provide_context(cards);
        cards
    }

    pub fn get(self) -> bool {
        self.0.get()
    }
}

/// Switches between small and large cards; shows what a tap leads to.
#[component]
pub fn CardSizeButton() -> impl IntoView {
    let LargeCards(large) = expect_context();
    let label =
        move || if large.get() { tr("Kleine Karten", "Small cards") } else { tr("Grosse Karten", "Large cards") };
    let toggle = move |_| {
        large.update(|l| *l = !*l);
        store_setting(&key(), if large.get_untracked() { "true" } else { "false" });
    };
    view! {
        <button type="button" class="button button--ghost button--icon card-size" title=label aria-label=label on:click=toggle>
            <svg viewBox="0 0 24 24" width="20" height="20" aria-hidden="true" fill="none"
                stroke="currentColor" stroke-width="1.8" stroke-linejoin="round">
                {move || if large.get() {
                    view! {
                        <rect x="4" y="4" width="6.5" height="6.5" rx="1.5" />
                        <rect x="13.5" y="4" width="6.5" height="6.5" rx="1.5" />
                        <rect x="4" y="13.5" width="6.5" height="6.5" rx="1.5" />
                        <rect x="13.5" y="13.5" width="6.5" height="6.5" rx="1.5" />
                    }.into_any()
                } else {
                    view! {
                        <rect x="4" y="4" width="16" height="6.5" rx="1.5" />
                        <rect x="4" y="13.5" width="16" height="6.5" rx="1.5" />
                    }.into_any()
                }}
            </svg>
        </button>
    }
}
