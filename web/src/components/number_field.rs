use leptos::prelude::*;

fn to_display(value: Option<f64>, percent: bool) -> String {
    match value {
        // NaN is an unfinished input (empty field), e.g. restored from the working copy.
        None => String::new(),
        Some(v) if v.is_nan() => String::new(),
        Some(v) if percent => format!("{}", (v * 100.0 * 1e6).round() / 1e6),
        Some(v) => format!("{v}"),
    }
}

/// Parses user input; a comma counts as decimal point. Empty is None if optional, else NaN.
fn parse(raw: &str, percent: bool, optional: bool) -> Option<f64> {
    let raw = raw.trim();
    if raw.is_empty() {
        return if optional { None } else { Some(f64::NAN) };
    }
    let parsed = raw.replacen(',', ".", 1).parse::<f64>().unwrap_or(f64::NAN);
    Some(if percent { parsed / 100.0 } else { parsed })
}

/// Same value, with NaN equal to NaN (like `Object.is`).
fn same(a: Option<f64>, b: Option<f64>) -> bool {
    match (a, b) {
        (None, None) => true,
        (Some(x), Some(y)) => x.to_bits() == y.to_bits() || (x.is_nan() && y.is_nan()),
        _ => false,
    }
}

/// Numeric input that keeps the raw text while typing and commits parsed numbers.
/// Percent fields store fractions (0.07) but display 7.
#[component]
pub fn NumberField(
    #[prop(into)] label: Signal<String>,
    #[prop(into)] value: Signal<Option<f64>>,
    #[prop(into)] on_change: Callback<Option<f64>>,
    /// Displayed unit, e.g. "CHF"; empty for none.
    #[prop(optional)]
    unit: &'static str,
    #[prop(optional)] percent: bool,
    /// Allows clearing the field (value becomes None).
    #[prop(optional)]
    optional: bool,
    #[prop(into, optional)] error: MaybeProp<String>,
    /// Short explanation shown below the field; empty for none.
    #[prop(optional)]
    hint: &'static str,
    /// Hides the label visually (it stays available to screen readers).
    #[prop(optional)]
    compact: bool,
) -> impl IntoView {
    let suffix = if percent { Some("%") } else { Some(unit).filter(|u| !u.is_empty()) };
    let text = RwSignal::new(to_display(value.get_untracked(), percent));

    // Re-sync the text only when the value was changed from outside (reload, discard, restore).
    Effect::new(move |_| {
        let current = value.get();
        if !same(parse(&text.get_untracked(), percent, optional), current) {
            text.set(to_display(current, percent));
        }
    });

    let has_error = move || error.get().is_some();
    view! {
        <label class="field" class:field--invalid=has_error>
            <span class=if compact { "visually-hidden" } else { "field__label" }>{move || label.get()}</span>
            <span class="field__control">
                <input
                    inputmode="decimal"
                    prop:value=move || text.get()
                    aria-invalid=move || has_error().to_string()
                    on:input=move |ev| {
                        let raw = event_target_value(&ev);
                        let parsed = parse(&raw, percent, optional);
                        text.set(raw);
                        on_change.run(parsed);
                    }
                />
                {suffix.map(|s| view! { <span class="field__unit">{s}</span> })}
            </span>
            {move || match error.get() {
                Some(message) => Some(view! { <span class="field__error">{message}</span> }.into_any()),
                None if !hint.is_empty() => Some(view! { <span class="field__hint">{hint}</span> }.into_any()),
                None => None,
            }}
        </label>
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_like_the_typescript_field() {
        assert_eq!(parse("7,5", true, false), Some(0.075));
        assert_eq!(parse(" 1200 ", false, false), Some(1200.0));
        assert!(parse("", false, false).unwrap().is_nan());
        assert_eq!(parse("", false, true), None);
        assert!(parse("abc", false, false).unwrap().is_nan());
    }

    #[test]
    fn displays_percentages_without_float_noise() {
        assert_eq!(to_display(Some(0.07), true), "7");
        assert_eq!(to_display(Some(0.005), true), "0.5");
        assert_eq!(to_display(Some(2026.0), false), "2026");
        assert_eq!(to_display(None, false), "");
        assert_eq!(to_display(Some(f64::NAN), false), "");
    }
}
