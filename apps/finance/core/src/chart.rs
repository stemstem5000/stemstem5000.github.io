//! Geometry for the charts: axis ticks and smooth curves.
//! Pure functions, so they are tested here and only drawn by the web crate.

/// Round tick values from 0 to at least `max`, about `count` of them (e.g. 0, 50k, 100k, …).
pub fn nice_ticks(max: f64, count: usize) -> Vec<f64> {
    if max.is_nan() || max <= 0.0 || max.is_infinite() {
        return vec![0.0, 1.0];
    }
    let raw_step = max / count.max(1) as f64;
    let magnitude = 10f64.powf(raw_step.log10().floor());
    let step = [1.0, 2.0, 2.5, 5.0, 10.0]
        .into_iter()
        .map(|m| m * magnitude)
        .find(|step| step * count as f64 >= max)
        .unwrap_or(10.0 * magnitude);
    let steps = (max / step).ceil() as usize;
    (0..=steps).map(|i| i as f64 * step).collect()
}

/// Like [`nice_ticks`], continued below 0 with the same step until `min` is covered.
pub fn signed_ticks(min: f64, max: f64, count: usize) -> Vec<f64> {
    let largest = max.max(-min);
    let step = nice_ticks(largest, count)[1];
    let steps = |reach: f64| if reach > 0.0 { (reach / step).ceil() as i32 } else { 0 };
    let up = if largest > 0.0 { steps(max) } else { 1 };
    (-steps(-min)..=up).map(|i| f64::from(i) * step).collect()
}

fn sign(x: f64) -> f64 {
    if x < 0.0 { -1.0 } else { 1.0 }
}

/// Tangent at an inner point (Steffen's method, monotone in x).
fn inner_tangent(p0: (f64, f64), p1: (f64, f64), p2: (f64, f64)) -> f64 {
    let h0 = p1.0 - p0.0;
    let h1 = p2.0 - p1.0;
    let s0 = (p1.1 - p0.1) / h0;
    let s1 = (p2.1 - p1.1) / h1;
    let p = (s0 * h1 + s1 * h0) / (h0 + h1);
    let tangent = (sign(s0) + sign(s1)) * s0.abs().min(s1.abs()).min(0.5 * p.abs());
    if tangent.is_finite() { tangent } else { 0.0 }
}

/// Tangent at an end point, from the neighbouring tangent.
fn end_tangent(p0: (f64, f64), p1: (f64, f64), neighbour: f64) -> f64 {
    let h = p1.0 - p0.0;
    if h == 0.0 { neighbour } else { (3.0 * (p1.1 - p0.1) / h - neighbour) / 2.0 }
}

/// SVG path commands for a smooth curve through `points` that never overshoots
/// (like d3's `curveMonotoneX`). Starts with `M` if `move_to`, otherwise with `L`.
pub fn monotone_path(points: &[(f64, f64)], move_to: bool) -> String {
    let Some(&first) = points.first() else { return String::new() };
    let mut path = format!("{}{:.2},{:.2}", if move_to { "M" } else { "L" }, first.0, first.1);
    if points.len() == 2 {
        path.push_str(&format!("L{:.2},{:.2}", points[1].0, points[1].1));
    }
    if points.len() <= 2 {
        return path;
    }

    let n = points.len();
    let mut tangents = vec![0.0; n];
    for i in 1..n - 1 {
        tangents[i] = inner_tangent(points[i - 1], points[i], points[i + 1]);
    }
    tangents[0] = end_tangent(points[0], points[1], tangents[1]);
    tangents[n - 1] = end_tangent(points[n - 2], points[n - 1], tangents[n - 2]);

    for i in 0..n - 1 {
        let (x0, y0) = points[i];
        let (x1, y1) = points[i + 1];
        let dx = (x1 - x0) / 3.0;
        path.push_str(&format!(
            "C{:.2},{:.2},{:.2},{:.2},{:.2},{:.2}",
            x0 + dx,
            y0 + dx * tangents[i],
            x1 - dx,
            y1 - dx * tangents[i + 1],
            x1,
            y1
        ));
    }
    path
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ticks_are_round_and_cover_the_maximum() {
        assert_eq!(nice_ticks(1_234_567.0, 5), vec![0.0, 250_000.0, 500_000.0, 750_000.0, 1_000_000.0, 1_250_000.0]);
        assert_eq!(nice_ticks(90.0, 5), vec![0.0, 20.0, 40.0, 60.0, 80.0, 100.0]);
        assert_eq!(nice_ticks(0.0, 5), vec![0.0, 1.0]);
    }

    #[test]
    fn signed_ticks_reach_below_zero_only_if_needed() {
        assert_eq!(signed_ticks(0.0, 90.0, 5), nice_ticks(90.0, 5));
        assert_eq!(signed_ticks(-30.0, 90.0, 5), vec![-40.0, -20.0, 0.0, 20.0, 40.0, 60.0, 80.0, 100.0]);
        assert_eq!(signed_ticks(-90.0, 0.0, 5).last(), Some(&0.0));
        assert_eq!(signed_ticks(0.0, 0.0, 5), vec![0.0, 1.0]);
    }

    #[test]
    fn straight_data_gives_a_straight_curve() {
        let path = monotone_path(&[(0.0, 0.0), (1.0, 1.0), (2.0, 2.0)], true);
        assert_eq!(path, "M0.00,0.00C0.33,0.33,0.67,0.67,1.00,1.00C1.33,1.33,1.67,1.67,2.00,2.00");
    }

    #[test]
    fn flat_after_a_rise_does_not_overshoot() {
        let path = monotone_path(&[(0.0, 0.0), (1.0, 10.0), (2.0, 10.0)], false);
        assert!(path.starts_with('L'));
        // the tangent at the middle point is 0, so the control points stay at y = 10
        assert!(path.contains("0.67,10.00,1.00,10.00C1.33,10.00"));
    }
}
