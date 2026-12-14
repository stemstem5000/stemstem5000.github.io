//! Formatting for texts produced by the core (checks). The user interface
//! formats with the browser's `Intl`; this matches its de-CH output.

use crate::math::round_cents;

/// CHF amount with up to two decimals and Swiss grouping, e.g. «CHF 1'250» or «CHF 2'149.5»
/// (with a no-break space after «CHF», and «CHF-850.5» for negative amounts, as Chrome writes it).
pub fn format_amount(value: f64) -> String {
    let rounded = round_cents(value);
    let cents = (rounded.abs() * 100.0).round() as u64;
    let (francs, rest) = (cents / 100, cents % 100);
    let digits = francs.to_string();
    let mut grouped = String::new();
    for (i, digit) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i) % 3 == 0 {
            grouped.push('\'');
        }
        grouped.push(digit);
    }
    let fraction = match rest {
        0 => String::new(),
        r if r % 10 == 0 => format!(".{}", r / 10),
        r => format!(".{r:02}"),
    };
    if rounded < 0.0 { format!("CHF-{grouped}{fraction}") } else { format!("CHF\u{a0}{grouped}{fraction}") }
}

#[cfg(test)]
mod tests {
    use super::format_amount;

    #[test]
    fn formats_like_intl_de_ch() {
        // Output of Intl.NumberFormat('de-CH', { style: 'currency', currency: 'CHF', maximumFractionDigits: 2 }).
        assert_eq!(format_amount(1250.0), "CHF\u{a0}1'250");
        assert_eq!(format_amount(2149.5), "CHF\u{a0}2'149.5");
        assert_eq!(format_amount(50.25), "CHF\u{a0}50.25");
        assert_eq!(format_amount(1_234_567.0), "CHF\u{a0}1'234'567");
        assert_eq!(format_amount(0.0), "CHF\u{a0}0");
        assert_eq!(format_amount(-850.5), "CHF-850.5");
    }
}
