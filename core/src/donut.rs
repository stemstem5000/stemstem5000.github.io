//! Geometry of the donut chart: one ring segment per value, clockwise from the top.

use crate::math::sum;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Ring {
    pub center_x: f64,
    pub center_y: f64,
    pub inner_radius: f64,
    pub outer_radius: f64,
    /// Gap between neighbouring segments, in degrees.
    pub padding_degrees: f64,
}

impl Ring {
    /// Point at `degrees` clockwise from the top.
    fn point(&self, radius: f64, degrees: f64) -> (f64, f64) {
        let radians = degrees.to_radians();
        (self.center_x + radius * radians.sin(), self.center_y - radius * radians.cos())
    }
}

/// SVG paths of the segments, in the order of `values`. Values ≤ 0 get an empty path.
pub fn segments(values: &[f64], ring: &Ring) -> Vec<String> {
    let visible = values.iter().filter(|v| **v > 0.0).count();
    let total = sum(values.iter().copied().filter(|v| *v > 0.0));
    if visible == 0 || total <= 0.0 {
        return vec![String::new(); values.len()];
    }
    if visible == 1 {
        return values.iter().map(|v| if *v > 0.0 { full_ring(ring) } else { String::new() }).collect();
    }
    let padding = ring.padding_degrees;
    let available = 360.0 - padding * visible as f64;
    let mut start = 0.0;
    values
        .iter()
        .map(|value| {
            if *value <= 0.0 {
                return String::new();
            }
            let sweep = available * value / total;
            let path = segment(ring, start, start + sweep);
            start += sweep + padding;
            path
        })
        .collect()
}

fn segment(ring: &Ring, from: f64, to: f64) -> String {
    let large = if to - from > 180.0 { 1 } else { 0 };
    let (ro, ri) = (ring.outer_radius, ring.inner_radius);
    let (x0, y0) = ring.point(ro, from);
    let (x1, y1) = ring.point(ro, to);
    let (x2, y2) = ring.point(ri, to);
    let (x3, y3) = ring.point(ri, from);
    format!(
        "M{x0:.2},{y0:.2} A{ro:.2},{ro:.2} 0 {large} 1 {x1:.2},{y1:.2} L{x2:.2},{y2:.2} A{ri:.2},{ri:.2} 0 {large} 0 {x3:.2},{y3:.2} Z"
    )
}

/// A closed ring (draw with `fill-rule="evenodd"`).
fn full_ring(ring: &Ring) -> String {
    let (cx, cy) = (ring.center_x, ring.center_y);
    let circle = |r: f64| {
        format!(
            "M{:.2},{:.2} A{r:.2},{r:.2} 0 1 1 {:.2},{:.2} A{r:.2},{r:.2} 0 1 1 {:.2},{:.2} Z",
            cx,
            cy - r,
            cx,
            cy + r,
            cx,
            cy - r
        )
    };
    format!("{} {}", circle(ring.outer_radius), circle(ring.inner_radius))
}

#[cfg(test)]
mod tests {
    use super::*;

    const RING: Ring =
        Ring { center_x: 100.0, center_y: 100.0, inner_radius: 60.0, outer_radius: 96.0, padding_degrees: 1.0 };

    #[test]
    fn starts_at_the_top_and_skips_empty_values() {
        let paths = segments(&[1.0, 0.0, 3.0], &RING);
        assert!(paths[0].starts_with("M100.00,4.00 "));
        assert!(paths[1].is_empty());
        // The larger segment covers more than half the ring.
        assert!(paths[2].contains(" 0 1 1 "));
    }

    #[test]
    fn draws_a_single_value_as_a_closed_ring() {
        let paths = segments(&[5.0], &RING);
        assert_eq!(paths[0].matches('A').count(), 4);
        assert!(segments(&[0.0], &RING)[0].is_empty());
    }
}
