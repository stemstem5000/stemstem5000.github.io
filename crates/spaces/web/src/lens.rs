//! The drop of glass over a row of tabs while its marker moves (tabs.rs): it
//! magnifies the tabs below it and bends them at its rim, with thin fringes of
//! colour, as Liquid Glass does on iOS.
//!
//! Safari cannot bend what lies behind an element, only what is in it. So the
//! drop holds a copy of the tabs, magnified and moved against the drop, and the
//! tabs themselves get a hole where the drop is. The bending is an SVG filter:
//! a picture says for each point from where it takes its colour.
//!
//! Moving and magnifying the copy in one `transform` puts it in the wrong place
//! inside a filter in Safari. It is moved with `left` and `top` instead.

use std::cell::Cell;

use leptos::prelude::*;
use wasm_bindgen::{Clamped, JsCast};
use web_sys::{CanvasRenderingContext2d, Element, HtmlCanvasElement, HtmlElement, ImageData};

/// How much larger the tabs are in the drop.
const MAGNIFY: f64 = 0.13;
/// How wide the rim is that bends, and how far at most.
const RIM_PX: f64 = 18.0;
const BEND_PX: f64 = 30.0;
/// The bending at the top and bottom, where the names are, compared to the ends.
const BEND_UPRIGHT: f64 = 0.4;
/// The fringes: how much further or less far they are bent than the tabs.
const FRINGES: [(&str, f64); 2] = [("a", 1.2), ("b", 0.82)];

/// A rectangle in the row, in pixels.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Area {
    pub left: f64,
    pub top: f64,
    pub width: f64,
    pub height: f64,
}

/// Where a point of a drop of `width` × `height` takes its colour from: the direction,
/// -1 to 1 each way. Nothing in the middle, more and more inwards near the rim.
fn bend(x: f64, y: f64, width: f64, height: f64) -> (f64, f64) {
    let radius = height.min(width) / 2.0;
    let nearest_x = x.clamp(radius, width - radius);
    let nearest_y = y.clamp(radius, height - radius);
    let (dx, dy) = (x - nearest_x, y - nearest_y);
    let from_middle = dx.hypot(dy);
    let to_rim = (radius - from_middle).max(0.0);
    if to_rim >= RIM_PX || from_middle == 0.0 {
        return (0.0, 0.0);
    }
    let strength = (1.0 - to_rim / RIM_PX).powi(2);
    (-dx / from_middle * strength, -dy / from_middle * strength * BEND_UPRIGHT)
}

/// The picture for the filter: red says how far sideways, green how far up or down.
fn bend_picture(width: f64, height: f64) -> Option<String> {
    let (columns, rows) = (width.round().max(1.0) as u32, height.round().max(1.0) as u32);
    let mut pixels = Vec::with_capacity((columns * rows * 4) as usize);
    for row in 0..rows {
        for column in 0..columns {
            let (x, y) = bend(f64::from(column) + 0.5, f64::from(row) + 0.5, f64::from(columns), f64::from(rows));
            let colour = |part: f64| (127.5 + part * 127.5).round() as u8;
            pixels.extend([colour(x), colour(y), 128, 255]);
        }
    }
    let canvas: HtmlCanvasElement = document().create_element("canvas").ok()?.dyn_into().ok()?;
    canvas.set_width(columns);
    canvas.set_height(rows);
    let context: CanvasRenderingContext2d = canvas.get_context("2d").ok()??.dyn_into().ok()?;
    let data = ImageData::new_with_u8_clamped_array_and_sh(Clamped(&pixels), columns, rows).ok()?;
    context.put_image_data(&data, 0.0, 0.0).ok()?;
    canvas.to_data_url().ok()
}

/// The outline of `tab` (its place in the row) without what the drop covers, for `clip-path`.
fn hole(tab: Area, drop: Area) -> String {
    let (x, y) = (drop.left - tab.left, drop.top - tab.top);
    let r = drop.height.min(drop.width) / 2.0;
    let (right, bottom) = (x + drop.width, y + drop.height);
    // The outer edge is generous: nothing of the tab itself is cut off.
    let (w, h) = (tab.width + 40.0, tab.height + 40.0);
    format!(
        "path(evenodd, \"M-40 -40H{w:.2}V{h:.2}H-40Z M{:.2} {y:.2}H{:.2}A{r:.2} {r:.2} 0 0 1 {:.2} {bottom:.2}H{:.2}A{r:.2} {r:.2} 0 0 1 {:.2} {y:.2}Z\")",
        x + r,
        right - r,
        right - r,
        x + r,
        x + r,
    )
}

/// Where `tab` is in its row.
pub fn area_of(tab: &HtmlElement) -> Area {
    Area {
        left: f64::from(tab.offset_left()),
        top: f64::from(tab.offset_top()),
        width: f64::from(tab.offset_width()),
        height: f64::from(tab.offset_height()),
    }
}

fn style(element: &HtmlElement, name: &str, value: &str) {
    let _ = element.style().set_property(name, value);
}

/// The drop in the marker of a row, there only while the marker moves.
pub struct Lens {
    root: HtmlElement,
    glass: HtmlElement,
    copy: HtmlElement,
    /// What of the filter follows the size of the drop, and what bends with which share.
    sized: Vec<Element>,
    bending: Vec<(Element, f64)>,
    filter: String,
    tabs: Vec<(HtmlElement, Area)>,
}

impl Lens {
    /// Puts the drop into `marker`, over `tabs`; `size` is about how large it gets.
    pub fn new(marker: &HtmlElement, tabs: &[HtmlElement], size: (f64, f64)) -> Option<Self> {
        thread_local!(static COUNT: Cell<u32> = const { Cell::new(0) });
        let id = format!("tab-lens-{}", COUNT.with(|count| count.replace(count.get() + 1)));
        let picture = bend_picture(size.0, size.1)?;
        let bent = |source: &str, name: &str| {
            format!(
                r#"<feDisplacementMap data-bend="{name}" in="{source}" in2="map" scale="0" xChannelSelector="R" yChannelSelector="G" result="bent-{name}"/>"#
            )
        };
        let root: HtmlElement = document().create_element("span").ok()?.dyn_into().ok()?;
        root.set_class_name("tab-lens");
        root.set_inner_html(&format!(
            r#"<svg width="0" height="0"><filter id="{id}" data-sized="" x="0" y="0" filterUnits="userSpaceOnUse" primitiveUnits="userSpaceOnUse" color-interpolation-filters="sRGB"><feImage data-sized="" href="{picture}" x="0" y="0" preserveAspectRatio="none" result="map"/><feColorMatrix in="SourceAlpha" values="0 0 0 0 1  0 0 0 0 .55  0 0 0 0 .1  0 0 0 .8 0" result="warm"/>{}<feColorMatrix in="SourceAlpha" values="0 0 0 0 .1  0 0 0 0 .45  0 0 0 0 1  0 0 0 .8 0" result="cool"/>{}{}<feMerge><feMergeNode in="bent-a"/><feMergeNode in="bent-b"/><feMergeNode in="bent-tabs"/></feMerge></filter></svg><span class="tab-lens__glass"><span class="tab-lens__tabs"></span></span><span class="tab-lens__rim"></span>"#,
            bent("warm", "a"),
            bent("cool", "b"),
            bent("SourceGraphic", "tabs"),
        ));
        let find = |selector: &str| root.query_selector(selector).ok().flatten();
        let glass: HtmlElement = find(".tab-lens__glass")?.dyn_into().ok()?;
        let copy: HtmlElement = find(".tab-lens__tabs")?.dyn_into().ok()?;
        let tabs: Vec<(HtmlElement, Area)> = tabs.iter().map(|tab| (tab.clone(), area_of(tab))).collect();
        for (tab, area) in &tabs {
            let twin: HtmlElement = document().create_element("span").ok()?.dyn_into().ok()?;
            twin.set_class_name("tab");
            twin.set_inner_html(&tab.inner_html());
            for (name, value) in
                [("left", area.left), ("top", area.top), ("width", area.width), ("height", area.height)]
            {
                style(&twin, name, &format!("{value}px"));
            }
            copy.append_child(&twin).ok()?;
        }
        let sized = root.query_selector_all("[data-sized]").ok()?;
        let sized = (0..sized.length()).filter_map(|i| sized.item(i)?.dyn_into().ok()).collect();
        let shares = FRINGES.into_iter().chain([("tabs", 1.0)]);
        let bending = shares.filter_map(|(name, share)| Some((find(&format!("[data-bend={name}]"))?, share))).collect();
        marker.append_child(&root).ok()?;
        Some(Self { root, glass, copy, sized, bending, filter: format!("url(#{id})"), tabs })
    }

    /// Draws the drop at `area`. `lift` is how far it is lifted (0: as flat as the marker
    /// at rest, 1: a drop), `bent` how strongly its rim bends (0 to 1).
    pub fn draw(&self, area: Area, lift: f64, bent: f64) {
        let larger = 1.0 + MAGNIFY * lift;
        // The middle of the drop shows what is below it.
        style(&self.copy, "left", &format!("{:.2}px", area.width / 2.0 - (area.left + area.width / 2.0) * larger));
        style(&self.copy, "top", &format!("{:.2}px", area.height / 2.0 - (area.top + area.height / 2.0) * larger));
        style(&self.copy, "transform", &format!("scale({larger:.4})"));
        let bend = BEND_PX * bent.clamp(0.0, 1.0);
        if bend < 0.5 {
            style(&self.glass, "filter", "none");
        } else {
            for element in &self.sized {
                let _ = element.set_attribute("width", &format!("{:.1}", area.width));
                let _ = element.set_attribute("height", &format!("{:.1}", area.height));
            }
            for (element, share) in &self.bending {
                let _ = element.set_attribute("scale", &format!("{:.1}", bend * share));
            }
            style(&self.glass, "filter", &self.filter);
        }
        for (tab, place) in &self.tabs {
            let covered = area.left < place.left + place.width && place.left < area.left + area.width;
            style(tab, "clip-path", &if covered { hole(*place, area) } else { "none".to_string() });
        }
    }
}

impl Drop for Lens {
    fn drop(&mut self) {
        for (tab, _) in &self.tabs {
            let _ = tab.style().remove_property("clip-path");
        }
        self.root.remove();
    }
}

#[cfg(test)]
mod tests {
    use super::{Area, bend, hole};

    #[test]
    fn only_the_rim_bends_and_always_inwards() {
        assert_eq!(bend(50.0, 32.0, 100.0, 64.0), (0.0, 0.0));
        let (left, _) = bend(1.0, 32.0, 100.0, 64.0);
        let (right, _) = bend(99.0, 32.0, 100.0, 64.0);
        assert!(left > 0.8 && right < -0.8);
        let (_, top) = bend(50.0, 1.0, 100.0, 64.0);
        assert!(top > 0.2 && top < left);
    }

    #[test]
    fn the_hole_is_where_the_drop_is() {
        let tab = Area { left: 100.0, top: 4.0, width: 80.0, height: 50.0 };
        let drop = Area { left: 90.0, top: -2.0, width: 100.0, height: 62.0 };
        assert!(hole(tab, drop).contains("M21.00 -6.00H59.00A31.00 31.00 0 0 1 59.00 56.00H21.00"));
    }
}
