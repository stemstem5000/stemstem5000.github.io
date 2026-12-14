pub fn sum<I: IntoIterator<Item = f64>>(values: I) -> f64 {
    values.into_iter().fold(0.0, |total, value| total + value)
}

/// Rounds like JavaScript's `Math.round` (halves towards +∞).
pub fn round(value: f64) -> f64 {
    (value + 0.5).floor()
}

/// Rounds to cents to avoid floating point noise like 0.30000000000000004.
pub fn round_cents(value: f64) -> f64 {
    round(value * 100.0) / 100.0
}

/// Division that yields 0 instead of NaN/Infinity for a zero divisor.
pub fn share(amount: f64, total: f64) -> f64 {
    if total > 0.0 { amount / total } else { 0.0 }
}
