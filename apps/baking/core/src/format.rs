//! Dates and durations as the app shows them.
use spaces_core::lang::tr;
use spaces_core::trf;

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
        ..=0 => tr("heute", "today").to_owned(),
        1 => tr("gestern", "yesterday").to_owned(),
        2..21 => trf!("vor {days} Tagen", "{days} days ago"),
        21..75 => trf!("vor {} Wochen", "{} weeks ago", round(days as f64 / 7.0)),
        75..548 => trf!("vor {} Monaten", "{} months ago", round(days as f64 / 30.0)),
        _ => trf!("vor {} Jahren", "{} years ago", round(days as f64 / 365.0)),
    }
}
