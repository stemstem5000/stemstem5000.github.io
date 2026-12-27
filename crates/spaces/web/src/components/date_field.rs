//! A day typed as in Switzerland (`TT.MM.JJJJ`). The browser's own date field
//! shows the browser's language (e.g. `mm/dd/yyyy`), whatever the page says.

use leptos::prelude::*;
use spaces_core::dates::{format_swiss_date, parse_swiss_date};
use spaces_core::lang::tr;

/// Text field for an optional day: `value` and `on_change` use `YYYY-MM-DD`.
/// Empty means no day; an impossible day is marked and not passed on.
#[component]
pub fn SwissDateInput(
    #[prop(into)] value: Signal<Option<String>>,
    #[prop(into)] on_change: Callback<Option<String>>,
    /// Name for screen readers, when no label surrounds the field.
    #[prop(optional, into)]
    label: Option<String>,
) -> impl IntoView {
    let shown = |day: Option<String>| day.as_deref().map(format_swiss_date).unwrap_or_default();
    let text = RwSignal::new(shown(value.get_untracked()));
    // Changed elsewhere (e.g. «Heute gebacken»): show the new day, unless the text already means it.
    Effect::new(move |_| {
        let day = value.get();
        let current = text.get_untracked();
        let means = if current.trim().is_empty() { None } else { parse_swiss_date(&current) };
        if means != day {
            text.set(shown(day));
        }
    });
    let invalid = move || text.with(|t| !t.trim().is_empty() && parse_swiss_date(t).is_none());
    view! {
        <input inputmode="decimal" autocomplete="off" placeholder=tr("TT.MM.JJJJ", "DD.MM.YYYY") aria-label=label
            class="date-input" class:date-input--invalid=invalid
            aria-invalid=move || invalid().to_string()
            prop:value=move || text.get()
            on:input=move |ev| {
                let typed = event_target_value(&ev);
                let day = parse_swiss_date(&typed);
                let empty = typed.trim().is_empty();
                text.set(typed);
                if empty || day.is_some() {
                    on_change.run(day);
                }
            }
            on:blur=move |_| {
                // «1.3.27» becomes «01.03.2027», so the year is beyond doubt.
                if let Some(day) = text.with_untracked(|t| parse_swiss_date(t)) {
                    text.set(format_swiss_date(&day));
                }
            } />
        <Show when=invalid>
            <span class="field__error">{tr("Bitte als Datum eingeben, z. B. 31.12.2026.", "Please enter a date, e.g. 31.12.2026.")}</span>
        </Show>
    }
}
