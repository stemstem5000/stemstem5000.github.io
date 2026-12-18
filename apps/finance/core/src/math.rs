pub fn sum<I: IntoIterator<Item = f64>>(values: I) -> f64 {
    values.into_iter().fold(0.0, |total, value| total + value)
}

/// Compound growth factor over `years` at the given annual `rate`.
pub fn growth_factor(rate: f64, years: f64) -> f64 {
    (1.0 + rate).powf(years)
}

/// Division that yields 0 instead of NaN/Infinity for a zero divisor.
pub fn safe_divide(numerator: f64, denominator: f64) -> f64 {
    if denominator == 0.0 { 0.0 } else { numerator / denominator }
}

pub fn approximately_equal(a: f64, b: f64) -> bool {
    const TOLERANCE: f64 = 1e-6;
    (a - b).abs() <= TOLERANCE * 1f64.max(a.abs()).max(b.abs())
}
