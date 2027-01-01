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

/// How closely sorted values lie together at `count` places from `from` to `to`, as a smooth
/// curve whose area is their share of 1: the bell of many results.
pub fn density(sorted: &[f64], from: f64, to: f64, count: usize) -> Vec<(f64, f64)> {
    let n = sorted.len();
    if n < 2 || to <= from || count < 2 {
        return Vec::new();
    }
    let quantile = |share: f64| sorted[((n - 1) as f64 * share) as usize];
    // Silverman's rule with the middle half, which a few enormous values do not widen.
    let spread = (quantile(0.75) - quantile(0.25)) / 1.34;
    let step = (to - from) / (count - 1) as f64;
    let width = (1.1 * spread * (n as f64).powf(-0.2)).max(step);
    let height = |x: f64| {
        let near = &sorted[sorted.partition_point(|v| *v < x - 4.0 * width)..];
        let sum: f64 =
            near.iter().take_while(|v| **v <= x + 4.0 * width).map(|v| (-((x - v) / width).powi(2) / 2.0).exp()).sum();
        sum / (n as f64 * width * std::f64::consts::TAU.sqrt())
    };
    (0..count).map(|i| from + step * i as f64).map(|x| (x, height(x))).collect()
}

/// An axis that is logarithmic or presses the large amounts together even more, just so much
/// that the middle is halfway between the ends. A few enormous results then do not push a bell
/// to the left.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CentredScale {
    middle: f64,
    /// 0 is logarithmic, 1 goes by the reciprocal.
    bend: f64,
    ends: (f64, f64),
}

impl CentredScale {
    /// With more, the far end would be squeezed so much that a bell rises again there instead of
    /// running out; then the middle stays a little left of halfway.
    const MOST: f64 = 0.4;

    /// For amounts above 0 with `from` < `middle` < `to`.
    pub fn new(from: f64, middle: f64, to: f64) -> Self {
        let with = |bend: f64| {
            let scale = Self { middle, bend, ends: (0.0, 1.0) };
            Self { ends: (scale.bent(from), scale.bent(to)), ..scale }
        };
        // The middle itself is at 0, so the ends are as far from it if they add up to 0.
        let leans_left = |bend: f64| with(bend).ends.0 + with(bend).ends.1 > 0.0;
        let (mut low, mut high) = (0.0, Self::MOST);
        if !leans_left(low) {
            return with(low);
        }
        if leans_left(high) {
            return with(high);
        }
        for _ in 0..40 {
            let bend = f64::midpoint(low, high);
            if leans_left(bend) { low = bend } else { high = bend }
        }
        with(low)
    }

    fn bent(&self, amount: f64) -> f64 {
        let log = (amount / self.middle).ln();
        if self.bend < 1e-6 { log } else { -(-self.bend * log).exp_m1() / self.bend }
    }

    /// Where the amount is: 0 at the lower end, 1 at the upper one.
    pub fn place(&self, amount: f64) -> f64 {
        let (from, to) = self.ends;
        (self.bent(amount) - from) / (to - from)
    }

    /// The amount at a place from 0 to 1.
    pub fn amount(&self, place: f64) -> f64 {
        let (from, to) = self.ends;
        let bent = from + (to - from) * place;
        self.middle * if self.bend < 1e-6 { bent } else { -(-self.bend * bent).ln_1p() / self.bend }.exp()
    }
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
    fn the_middle_is_halfway_even_with_large_amounts_above() {
        let scale = CentredScale::new(3_000.0, 9_000.0, 50_000.0);
        for (amount, place) in [(3_000.0, 0.0), (9_000.0, 0.5), (50_000.0, 1.0)] {
            assert!((scale.place(amount) - place).abs() < 1e-6, "{amount}");
        }
        for place in [0.0, 0.2, 0.5, 0.9, 1.0] {
            assert!((scale.place(scale.amount(place)) - place).abs() < 1e-9);
        }
        // Enormous ones: closer to the middle than the 22 % of a logarithmic axis.
        let scale = CentredScale::new(3_000.0, 9_000.0, 400_000.0);
        assert!((0.35..0.5).contains(&scale.place(9_000.0)) && (scale.place(400_000.0) - 1.0).abs() < 1e-9);
        // Where the small amounts reach further, it stays logarithmic.
        let scale = CentredScale::new(1.0, 100.0, 1_000.0);
        assert!((scale.place(10.0) - 1.0 / 3.0).abs() < 1e-9 && (scale.amount(1.0 / 3.0) - 10.0).abs() < 1e-9);
    }

    #[test]
    fn signed_ticks_reach_below_zero_only_if_needed() {
        assert_eq!(signed_ticks(0.0, 90.0, 5), nice_ticks(90.0, 5));
        assert_eq!(signed_ticks(-30.0, 90.0, 5), vec![-40.0, -20.0, 0.0, 20.0, 40.0, 60.0, 80.0, 100.0]);
        assert_eq!(signed_ticks(-90.0, 0.0, 5).last(), Some(&0.0));
        assert_eq!(signed_ticks(0.0, 0.0, 5), vec![0.0, 1.0]);
    }

    #[test]
    fn the_density_is_a_bell_with_an_area_of_one() {
        // Evenly spread shares of a logistic distribution around 100.
        let values: Vec<f64> =
            (1..1000).map(|i| f64::from(i) / 1000.0).map(|p| 100.0 + 5.0 * (p / (1.0 - p)).ln()).collect();
        let curve = density(&values, 40.0, 160.0, 121);
        let area: f64 = curve.iter().map(|(_, height)| height).sum();
        assert!((area - 1.0).abs() < 0.01, "{area}");
        let top = curve.iter().max_by(|a, b| a.1.total_cmp(&b.1)).unwrap();
        assert!((top.0 - 100.0).abs() <= 1.0);
        assert!((curve[40].1 - curve[80].1).abs() < 1e-4);
        assert!(density(&[5.0], 0.0, 10.0, 11).is_empty());
        // All the same: a narrow peak instead of nothing.
        assert!(density(&[5.0; 10], 0.0, 10.0, 11).iter().all(|(_, height)| height.is_finite()));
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
