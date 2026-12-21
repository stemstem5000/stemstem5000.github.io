//! Stacked area chart of the year-end balance per asset, drawn as SVG.

use finanzapp_core::chart::{monotone_path, nice_ticks};
use finanzapp_core::{Amounts, Asset, AssetCategory, Drawdown, Projection};
use leptos::html::Div;
use leptos::prelude::*;
use wasm_bindgen::JsCast;
use wasm_bindgen::closure::Closure;
use web_sys::{ResizeObserver, ResizeObserverEntry};

use crate::browser::{format_chf, format_compact};

/// Categorical slots in fixed order: colour follows the asset's position, never its rank.
const SERIES_VARS: [&str; 8] =
    ["--series-1", "--series-2", "--series-3", "--series-4", "--series-5", "--series-6", "--series-7", "--series-8"];

const HEIGHT: f64 = 340.0;
const TOP: f64 = 8.0;
const BOTTOM: f64 = 28.0;
const LEFT: f64 = 64.0;
const RIGHT: f64 = 8.0;

#[derive(Clone, PartialEq)]
struct Series {
    id: String,
    name: String,
    color: String,
}

/// Cash at the bottom of the stack in its own blue-grey; invested assets keep their colour slot.
fn series_of(assets: &[Asset]) -> Vec<Series> {
    let cash = assets.iter().filter(|a| a.category == AssetCategory::Cash);
    let invested = assets.iter().filter(|a| a.category != AssetCategory::Cash);
    cash.map(|a| Series { id: a.id.clone(), name: a.name.clone(), color: "var(--series-cash)".into() })
        .chain(invested.enumerate().map(|(i, a)| Series {
            id: a.id.clone(),
            name: a.name.clone(),
            color: format!("var({})", SERIES_VARS[i % SERIES_VARS.len()]),
        }))
        .collect()
}

/// The colour an asset has in the chart, so tables can mark assets the same way.
pub fn asset_color(assets: &[Asset], id: &str) -> String {
    series_of(assets).into_iter().find(|s| s.id == id).map_or_else(|| "var(--series-neutral)".into(), |s| s.color)
}

/// Width of the chart container, kept up to date with a ResizeObserver.
fn observe_width(container: NodeRef<Div>) -> RwSignal<f64> {
    let width = RwSignal::new(720.0);
    let observer = StoredValue::new_local(None::<(ResizeObserver, Closure<dyn Fn(js_sys::Array)>)>);
    Effect::new(move |_| {
        let Some(element) = container.get() else { return };
        width.set(f64::from(element.client_width()));
        let callback = Closure::<dyn Fn(js_sys::Array)>::new(move |entries: js_sys::Array| {
            if let Ok(entry) = entries.get(0).dyn_into::<ResizeObserverEntry>() {
                width.try_set(entry.content_rect().width());
            }
        });
        if let Ok(resize) = ResizeObserver::new(callback.as_ref().unchecked_ref()) {
            resize.observe(&element);
            observer.set_value(Some((resize, callback)));
        }
    });
    on_cleanup(move || {
        observer.try_update_value(|stored| {
            if let Some((resize, _)) = stored.take() {
                resize.disconnect();
            }
        });
    });
    width
}

/// The balances at the end of a year.
#[derive(Clone, PartialEq)]
pub struct ChartYear {
    year: i32,
    balances: Amounts,
    total: f64,
}

pub fn projection_years(projection: &Projection) -> Vec<ChartYear> {
    projection
        .rows
        .iter()
        .map(|r| ChartYear { year: r.year, balances: r.balances.clone(), total: r.total })
        .collect()
}

pub fn drawdown_years(drawdown: &Drawdown) -> Vec<ChartYear> {
    drawdown
        .rows
        .iter()
        .map(|r| ChartYear { year: r.year, balances: r.balances.clone(), total: r.total })
        .collect()
}

#[component]
pub fn WealthChart(
    #[prop(into)] years: Signal<Vec<ChartYear>>,
    #[prop(into)] assets: Signal<Vec<Asset>>,
    /// The year the money runs out, marked in the chart.
    #[prop(into)]
    runs_out: Signal<Option<i32>>,
) -> impl IntoView {
    let container = NodeRef::<Div>::new();
    let width = observe_width(container);
    let hover = RwSignal::new(None::<usize>);
    let series = Memo::new(move |_| assets.with(|a| series_of(a)));

    let legend = move || {
        let mut items = series.get();
        items.reverse();
        items
            .into_iter()
            .map(|s| view! { <li><span class="legend__swatch" style:background=s.color aria-hidden="true"></span>{s.name}</li> })
            .collect_view()
    };

    let chart = move || {
        let width = width.get().max(200.0);
        let series = series.get();
        years.with(|rows| {
            let n = rows.len();
            let plot_width = width - LEFT - RIGHT;
            let plot_height = HEIGHT - TOP - BOTTOM;
            let x = move |i: usize| LEFT + if n > 1 { plot_width * i as f64 / (n - 1) as f64 } else { plot_width / 2.0 };
            let max_total = rows.iter().map(|r| r.total).fold(0.0, f64::max);
            let ticks = nice_ticks(max_total, 4);
            let top_value = *ticks.last().unwrap_or(&1.0);
            let y = move |value: f64| TOP + plot_height * (1.0 - value / top_value);

            // Cumulative stack per series and year: (lower, upper).
            let mut lower = vec![0.0; n];
            let areas = series
                .iter()
                .map(|s| {
                    let upper: Vec<f64> = rows
                        .iter()
                        .zip(&lower)
                        .map(|(row, base)| base + row.balances.get(&s.id).copied().unwrap_or(0.0))
                        .collect();
                    let top_points: Vec<(f64, f64)> = upper.iter().enumerate().map(|(i, v)| (x(i), y(*v))).collect();
                    let base_points: Vec<(f64, f64)> = lower.iter().enumerate().rev().map(|(i, v)| (x(i), y(*v))).collect();
                    let fill = format!("{}{}Z", monotone_path(&top_points, true), monotone_path(&base_points, false));
                    let line = monotone_path(&top_points, true);
                    lower = upper;
                    view! {
                        <path d=fill style:fill=s.color.clone() fill-opacity="0.9"></path>
                        <path d=line class="chart__line"></path>
                    }
                })
                .collect_view();

            let grid = ticks
                .iter()
                .map(|tick| {
                    let ty = y(*tick);
                    view! {
                        <line class="chart__grid" x1=LEFT x2=width - RIGHT y1=ty y2=ty></line>
                        <text class="chart__tick" x=LEFT - 8.0 y=ty + 4.0 text-anchor="end">{format_compact(*tick)}</text>
                    }
                })
                .collect_view();

            let step = if n > 1 { (56.0 / (plot_width / (n - 1) as f64)).ceil().max(1.0) as usize } else { 1 };
            let x_labels = rows
                .iter()
                .enumerate()
                .filter(|(i, _)| i % step == 0)
                .map(|(i, row)| view! { <text class="chart__tick" x=x(i) y=HEIGHT - 8.0 text-anchor="middle">{row.year}</text> })
                .collect_view();

            let cursor = hover.get().filter(|i| *i < n).map(|i| {
                view! { <line class="chart__cursor" x1=x(i) x2=x(i) y1=TOP y2=TOP + plot_height></line> }
            });

            let marker = runs_out.get().and_then(|year| rows.iter().position(|r| r.year == year)).map(|i| {
                // The label stays inside the chart, on the side with more room.
                let (anchor, offset) = if x(i) > width / 2.0 { ("end", -6.0) } else { ("start", 6.0) };
                view! {
                    <line class="chart__marker" x1=x(i) x2=x(i) y1=TOP y2=TOP + plot_height></line>
                    <text class="chart__marker-label" x=x(i) + offset y=TOP + 12.0 text-anchor=anchor>"Geld aufgebraucht"</text>
                }
            });

            let pick = move |ev: leptos::ev::MouseEvent| {
                if n == 0 {
                    return;
                }
                let position = (f64::from(ev.offset_x()) - LEFT) / plot_width * (n.max(2) - 1) as f64;
                hover.set(Some(position.round().clamp(0.0, (n - 1) as f64) as usize));
            };

            view! {
                <svg
                    class="chart__svg"
                    width=width
                    height=HEIGHT
                    viewBox=format!("0 0 {width} {HEIGHT}")
                    role="img"
                    aria-label="Vermögensentwicklung pro Anlage"
                    on:mousemove=pick
                    on:mouseleave=move |_| hover.set(None)
                >
                    {grid}
                    {areas}
                    <line class="chart__axis" x1=LEFT x2=width - RIGHT y1=TOP + plot_height y2=TOP + plot_height></line>
                    {x_labels}
                    {marker}
                    {cursor}
                </svg>
            }
        })
    };

    let tooltip = move || {
        let index = hover.get()?;
        let width = width.get();
        years.with(|rows| {
            let n = rows.len();
            let row = rows.get(index)?;
            let mut items: Vec<(Series, f64)> = series
                .get()
                .into_iter()
                .map(|s| {
                    let v = row.balances.get(&s.id).copied().unwrap_or(0.0);
                    (s, v)
                })
                .collect();
            items.sort_by(|a, b| b.1.total_cmp(&a.1));
            let x = LEFT + if n > 1 { (width - LEFT - RIGHT) * index as f64 / (n - 1) as f64 } else { 0.0 };
            // Keep the box inside the chart: show it left of the cursor in the right half.
            let (side, offset) = if x > width / 2.0 { ("right", width - x + 12.0) } else { ("left", x + 12.0) };
            Some(view! {
                <div class="chart__tooltip" style=format!("{side}: {offset}px")>
                    <p class="chart__tooltip-title">"Ende " {row.year}</p>
                    {items.into_iter().map(|(s, value)| view! {
                        <p class="chart__tooltip-item">
                            <span class="legend__swatch" style:background=s.color aria-hidden="true"></span>
                            {s.name} ": " {format_chf(value)}
                        </p>
                    }).collect_view()}
                    <p class="chart__tooltip-total">
                        <span class="legend__swatch" aria-hidden="true"></span>
                        "Total: " {format_chf(row.total)}
                    </p>
                </div>
            })
        })
    };

    view! {
        <section class="card">
            <h2>"Vermögensentwicklung"</h2>
            <p class="muted">"Jahresendbestand pro Anlage, gestapelt (nominal)"</p>
            <ul class="legend">{legend}</ul>
            <div class="chart" node_ref=container>
                {chart}
                {tooltip}
            </div>
        </section>
    }
}
