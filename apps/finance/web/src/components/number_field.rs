use std::borrow::Cow;

use leptos::prelude::*;

use super::info::Info;

/// Thousands separator as `Intl` writes it for de-CH (`1’234`), like the rest of the app.
const GROUP_SEPARATOR: char = '’';

/// Writes `40000` as `40’000` and `-1234.5` as `-1’234.5`; the decimals stay as they are.
fn group_thousands(text: &str) -> String {
    let (sign, digits) = text.strip_prefix('-').map_or(("", text), |rest| ("-", rest));
    let (whole, fraction) = digits.split_once('.').map_or((digits, None), |(w, f)| (w, Some(f)));
    if !whole.bytes().all(|b| b.is_ascii_digit()) {
        return text.to_owned();
    }
    let mut grouped = String::new();
    for (i, digit) in whole.chars().enumerate() {
        if i > 0 && (whole.len() - i) % 3 == 0 {
            grouped.push(GROUP_SEPARATOR);
        }
        grouped.push(digit);
    }
    match fraction {
        Some(fraction) => format!("{sign}{grouped}.{fraction}"),
        None => format!("{sign}{grouped}"),
    }
}

fn to_display(value: Option<f64>, percent: bool, grouped: bool) -> String {
    match value {
        // An invalid entry from before (e.g. after switching tabs) shows as an empty field, not «NaN».
        None => String::new(),
        Some(v) if v.is_nan() => String::new(),
        Some(v) if percent => format!("{}", (v * 100.0 * 1e6).round() / 1e6),
        Some(v) if grouped && v.is_finite() => group_thousands(&format!("{v}")),
        Some(v) => format!("{v}"),
    }
}

/// Parses user input. A comma counts as decimal point; apostrophes and spaces
/// (Swiss thousands separators such as `6'500` or `6 500`) are ignored.
/// Empty is None if optional, else NaN.
fn parse(raw: &str, percent: bool, optional: bool) -> Option<f64> {
    let cleaned: String =
        raw.chars().filter(|c| !matches!(c, '\'' | '’' | '‘' | '`' | '´') && !c.is_whitespace()).collect();
    if cleaned.is_empty() {
        return if optional { None } else { Some(f64::NAN) };
    }
    let parsed = cleaned.replacen(',', ".", 1).parse::<f64>().unwrap_or(f64::NAN);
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
/// Percent fields store fractions (0.07) but display 7. Amounts in CHF show
/// thousands separators once the field is left.
#[component]
pub fn NumberField(
    label: &'static str,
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
    #[prop(into, optional)]
    hint: Cow<'static, str>,
    /// Longer explanation behind an info symbol next to the label; empty for none.
    #[prop(optional)]
    info: &'static str,
    /// The field's path in validation messages, so a message can lead to it.
    #[prop(into, optional)]
    path: MaybeProp<String>,
    /// Shown while the field is empty, e.g. the estimate used instead.
    #[prop(into, optional)]
    placeholder: MaybeProp<String>,
    /// What an empty field stands for: typing exactly it does not clear the field.
    #[prop(default = None)]
    fallback: Option<f64>,
) -> impl IntoView {
    let suffix = if percent { Some("%") } else { Some(unit).filter(|u| !u.is_empty()) };
    let grouped = !percent && unit == "CHF";
    let text = RwSignal::new(to_display(value.get_untracked(), percent, grouped));

    // Re-sync the text only when the value was changed from outside (reload, discard, restore).
    Effect::new(move |_| {
        let current = value.get();
        if !same(parse(&text.get_untracked(), percent, optional).or(fallback), current.or(fallback)) {
            text.set(to_display(current, percent, grouped));
        }
    });

    // Leaving the field shows a valid amount the way the app writes amounts.
    let tidy = move |_| {
        if let Some(parsed) = parse(&text.get_untracked(), percent, optional)
            && parsed.is_finite()
        {
            text.set(to_display(Some(parsed), percent, grouped));
        }
    };

    let has_error = move || error.get().is_some();
    view! {
        <label class="field" class:field--invalid=has_error>
            <span class="field__label">
                {label}
                {(!info.is_empty()).then(|| view! { <Info about=label>{info}</Info> })}
            </span>
            <span class="field__control">
                <input
                    inputmode="decimal"
                    // Without the info symbol, which is inside the label.
                    aria-label=(!info.is_empty()).then_some(label)
                    data-path=move || path.get()
                    placeholder=move || placeholder.get()
                    prop:value=move || text.get()
                    aria-invalid=move || has_error().to_string()
                    on:input=move |ev| {
                        let raw = event_target_value(&ev);
                        let parsed = parse(&raw, percent, optional);
                        text.set(raw);
                        on_change.run(parsed);
                    }
                    on:blur=tidy
                />
                {suffix.map(|s| view! { <span class="field__unit">{s}</span> })}
            </span>
            {move || match error.get() {
                Some(message) => Some(view! { <span class="field__error">{message}</span> }.into_any()),
                None if !hint.is_empty() => Some(view! { <span class="field__hint">{hint.to_string()}</span> }.into_any()),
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
    fn parses_swiss_thousands_separators() {
        assert_eq!(parse("6'500", false, false), Some(6500.0));
        assert_eq!(parse("6’500", false, false), Some(6500.0));
        assert_eq!(parse("1 250 000", false, false), Some(1_250_000.0));
        assert_eq!(parse("6\u{a0}500,50", false, false), Some(6500.5));
        assert_eq!(parse("-1'200", false, false), Some(-1200.0));
        assert!(parse("'", false, false).unwrap().is_nan());
    }

    #[test]
    fn displays_percentages_without_float_noise() {
        assert_eq!(to_display(Some(0.07), true, false), "7");
        assert_eq!(to_display(Some(0.005), true, false), "0.5");
        assert_eq!(to_display(Some(2026.0), false, false), "2026");
        assert_eq!(to_display(None, false, false), "");
        assert_eq!(to_display(Some(f64::NAN), true, false), "");
        assert_eq!(to_display(Some(f64::NAN), false, true), "");
    }

    #[test]
    fn displays_amounts_with_thousands_separators() {
        assert_eq!(to_display(Some(40000.0), false, true), "40’000");
        assert_eq!(to_display(Some(1_234_567.25), false, true), "1’234’567.25");
        assert_eq!(to_display(Some(-1200.0), false, true), "-1’200");
        assert_eq!(to_display(Some(999.0), false, true), "999");
        assert_eq!(to_display(Some(0.0), false, true), "0");
        // Display and parsing round-trip.
        assert_eq!(parse(&to_display(Some(1_234_567.25), false, true), false, false), Some(1_234_567.25));
    }
}
