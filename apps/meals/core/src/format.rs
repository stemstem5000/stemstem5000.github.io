//! Dates and durations as the app shows them.

use crate::dates::weekday_index;
use crate::labels::WEEKDAY_SHORT;

fn parts(date: &str) -> (String, u32, u32) {
    let number = |r: std::ops::Range<usize>| date.get(r).and_then(|t| t.parse::<u32>().ok()).unwrap_or(0);
    (date.get(0..4).unwrap_or("").to_owned(), number(5..7), number(8..10))
}

/// «Fr 18.12.»
pub fn format_day(date: &str) -> String {
    let (_, m, d) = parts(date);
    format!("{} {d}.{m}.", WEEKDAY_SHORT[weekday_index(date)])
}

/// «18.12.2026»
pub fn format_date(date: &str) -> String {
    let (y, m, d) = parts(date);
    format!("{d}.{m}.{y}")
}

/// `Math.round` for positive numbers.
fn round(value: f64) -> i64 {
    (value + 0.5).floor() as i64
}

/// «heute», «vor 3 Tagen», «vor 5 Wochen»
pub fn format_ago(days: i64) -> String {
    match days {
        ..=0 => "heute".to_owned(),
        1 => "gestern".to_owned(),
        2..21 => format!("vor {days} Tagen"),
        21..75 => format!("vor {} Wochen", round(days as f64 / 7.0)),
        _ => format!("vor {} Monaten", round(days as f64 / 30.0)),
    }
}
