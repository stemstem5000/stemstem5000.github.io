//! Dates and durations as the app shows them.

/// «18.12.2026»
pub fn format_date(date: &str) -> String {
    let number = |r: std::ops::Range<usize>| date.get(r).and_then(|t| t.parse::<u32>().ok()).unwrap_or(0);
    format!("{}.{}.{}", number(8..10), number(5..7), date.get(0..4).unwrap_or(""))
}

/// `Math.round` for positive numbers.
fn round(value: f64) -> i64 {
    (value + 0.5).floor() as i64
}

/// «heute», «vor 3 Tagen», «vor 5 Wochen», «vor 2 Jahren»
pub fn format_ago(days: i64) -> String {
    match days {
        ..=0 => "heute".to_owned(),
        1 => "gestern".to_owned(),
        2..21 => format!("vor {days} Tagen"),
        21..75 => format!("vor {} Wochen", round(days as f64 / 7.0)),
        75..548 => format!("vor {} Monaten", round(days as f64 / 30.0)),
        _ => format!("vor {} Jahren", round(days as f64 / 365.0)),
    }
}
