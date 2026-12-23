//! Stacked area charts of the year-end balance per asset, drawn as SVG: one each for the
//! cases (not investing, bear, base and bull), side by side to swipe through.

use finanzapp_core::chart::{monotone_path, nice_ticks};
use finanzapp_core::math::growth_factor;
use finanzapp_core::{
    Amounts, Asset, AssetCategory, Course, FinancialPlan, PlanEvaluation, RowKind, Scenario, scenario_course,
    wealth_milestones,
};
use leptos::html::Div;
use leptos::prelude::*;
use wasm_bindgen::JsCast;
use wasm_bindgen::closure::Closure;
use web_sys::{ResizeObserver, ResizeObserverEntry, ScrollBehavior, ScrollToOptions};

use super::scenarios::{description, name};
use spaces_web::tabs::slide_marker;
use crate::browser::{format_chf, format_compact, today};

/// Categorical slots in fixed order: colour follows the asset's position, never its rank.
const SERIES_VARS: [&str; 8] =
    ["--series-1", "--series-2", "--series-3", "--series-4", "--series-5", "--series-6", "--series-7", "--series-8"];

const HEIGHT: f64 = 340.0;
pub(super) const TOP: f64 = 8.0;
pub(super) const BOTTOM: f64 = 28.0;
pub(super) const LEFT: f64 = 64.0;
/// Room for half a year label, which the edge of a slide would cut off.
pub(super) const RIGHT: f64 = 18.0;

/// Position of the base case in [`Scenario::CASES`]: the chart shown first.
pub const BASE: usize = 2;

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
pub(super) fn observe_width(container: NodeRef<Div>) -> RwSignal<f64> {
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

/// Every how many years there is room for a label.
pub(super) fn label_step(plot_width: f64, years: usize) -> usize {
    if years > 1 { (56.0 / (plot_width / (years - 1) as f64)).ceil().max(1.0) as usize } else { 1 }
}

/// Keeps the tooltip inside the chart: beside the cursor on the side with more room, on a
/// phone at the edge of that side.
pub(super) fn tooltip_position(x: f64, width: f64) -> String {
    match (x > width / 2.0, width < 480.0) {
        (true, true) => "left: 0".to_owned(),
        (false, true) => "right: 0".to_owned(),
        (true, false) => format!("right: {}px", width - x + 12.0),
        (false, false) => format!("left: {}px", x + 12.0),
    }
}

/// A round sum in the space of a year: `250T`, `1 Mio.`.
fn format_short(sum: f64) -> String {
    if sum < 1e6 { format!("{}T", sum / 1e3) } else { format_compact(sum) }
}

/// The balances at the end of a year.
#[derive(Clone, PartialEq)]
struct ChartYear {
    year: i32,
    balances: Amounts,
    total: f64,
    /// `total` in today's purchasing power; None for past years.
    total_real: Option<f64>,
}

/// What the chart of one case shows.
#[derive(Clone, PartialEq)]
struct ChartCase {
    years: Vec<ChartYear>,
    /// The year the money runs out, marked in the chart.
    runs_out: Option<i32>,
    /// Round sums on the way to retirement, with the position of the year that reaches them.
    milestones: Vec<(f64, usize)>,
}

fn chart_case(plan: &FinancialPlan, scenario: Scenario) -> ChartCase {
    match scenario_course(plan, scenario, today()) {
        Course::Working(p) => ChartCase {
            milestones: wealth_milestones(&p.rows.iter().map(|r| r.total).collect::<Vec<_>>()),
            years: p
                .rows
                .into_iter()
                .map(|r| {
                    let years = f64::from(r.year - plan.assumptions.current_year());
                    let real = r.total / growth_factor(plan.assumptions.inflation, years);
                    let total_real = (r.kind != RowKind::Actual).then_some(real);
                    ChartYear { year: r.year, balances: r.balances, total: r.total, total_real }
                })
                .collect(),
            runs_out: None,
        },
        Course::Retired(d) => ChartCase {
            years: d
                .rows
                .into_iter()
                .map(|r| {
                    let total_real = (r.kind != RowKind::Actual).then_some(r.total_real);
                    ChartYear { year: r.year, balances: r.balances, total: r.total, total_real }
                })
                .collect(),
            runs_out: d.runs_out,
            milestones: Vec::new(),
        },
    }
}

#[component]
pub fn WealthChart(
    #[prop(into)] evaluated: Signal<(FinancialPlan, PlanEvaluation)>,
    /// The case shown, shared with the other charts of the projection.
    active: RwSignal<usize>,
) -> impl IntoView {
    let container = NodeRef::<Div>::new();
    let slides = NodeRef::<Div>::new();
    let width = observe_width(container);
    // The year pointed at, the same in the charts of all cases.
    let hover = RwSignal::new(None::<usize>);
    let series = Memo::new(move |_| evaluated.with(|(plan, _)| series_of(&plan.assets)));
    let cases = Memo::new(move |_| evaluated.with(|(plan, _)| Scenario::CASES.map(|s| chart_case(plan, s))));
    let retired = move || evaluated.with(|(_, e)| e.drawdown.is_some());
    // Each case fills its chart; how far apart they are show the axis and the years at the milestones.
    let ticks = Memo::new(move |_| {
        cases.with(|cases| cases.each_ref().map(|c| nice_ticks(c.years.iter().map(|r| r.total).fold(0.0, f64::max), 4)))
    });

    let on_scroll = follow_case(active, slides, width.into());

    let legend = move || {
        let mut items = series.get();
        items.reverse();
        items
            .into_iter()
            .map(|s| view! { <li><span class="legend__swatch" style:background=s.color aria-hidden="true"></span>{s.name}</li> })
            .collect_view()
    };

    let chart = move |index: usize| {
        let width = width.get().max(200.0);
        let series = series.get();
        let ticks = ticks.with(|ticks| ticks[index].clone());
        cases.with(|cases| {
            let ChartCase { years: rows, runs_out, milestones } = &cases[index];
            let n = rows.len();
            let plot_width = width - LEFT - RIGHT;
            let plot_height = HEIGHT - TOP - BOTTOM;
            let x = move |i: usize| LEFT + if n > 1 { plot_width * i as f64 / (n - 1) as f64 } else { plot_width / 2.0 };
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

            let step = label_step(plot_width, n);
            let x_labels = rows
                .iter()
                .enumerate()
                .filter(|(i, _)| i % step == 0)
                .map(|(i, row)| view! { <text class="chart__tick" x=x(i) y=HEIGHT - 8.0 text-anchor="middle">{row.year}</text> })
                .collect_view();

            let cursor = hover.get().filter(|i| *i < n).map(|i| {
                view! { <line class="chart__cursor" x1=x(i) x2=x(i) y1=TOP y2=TOP + plot_height></line> }
            });

            let marker = runs_out.and_then(|year| rows.iter().position(|r| r.year == year)).map(|i| {
                // The label stays inside the chart, on the side with more room.
                let (anchor, offset) = if x(i) > width / 2.0 { ("end", -6.0) } else { ("start", 6.0) };
                view! {
                    <line class="chart__marker" x1=x(i) x2=x(i) y1=TOP y2=TOP + plot_height></line>
                    <text class="chart__marker-label" x=x(i) + offset y=TOP + 12.0 text-anchor=anchor>"Geld aufgebraucht"</text>
                }
            });

            // From the highest down, so that where the labels get too close the larger sum keeps its own.
            // Left edge and height of the label placed last.
            let mut placed = (f64::INFINITY, f64::NEG_INFINITY);
            let milestone_marks = milestones
                .iter()
                .rev()
                .map(|(sum, i)| {
                    let (px, py) = (x(*i), y(rows[*i].total));
                    let amount = format_short(*sum);
                    // About 7px per character, the year has four.
                    let left = px - 8.0 - 7.0 * amount.chars().count().max(4) as f64;
                    let fits = left >= LEFT && (px - 8.0 < placed.0 || py - placed.1 >= 32.0);
                    if fits {
                        placed = (left, py);
                    }
                    view! {
                        <circle class="chart__sum-point" cx=px cy=py r="4"></circle>
                        {fits.then(|| view! {
                            <text class="chart__sum-label" x=px - 8.0 y=py - 19.0 text-anchor="end">{rows[*i].year}</text>
                            <text class="chart__sum-label" x=px - 8.0 y=py - 5.0 text-anchor="end">{amount}</text>
                        })}
                    }
                })
                .collect_view();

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
                    aria-label=format!("Vermögensentwicklung pro Anlage, {}", name(Scenario::CASES[index]))
                    on:mousemove=pick
                    on:mouseleave=move |_| hover.set(None)
                >
                    {grid}
                    {areas}
                    <line class="chart__axis" x1=LEFT x2=width - RIGHT y1=TOP + plot_height y2=TOP + plot_height></line>
                    {x_labels}
                    {marker}
                    {cursor}
                    {milestone_marks}
                </svg>
            }
        })
    };

    let tooltip = move || {
        let index = hover.get()?;
        let width = width.get();
        cases.with(|cases| {
            let rows = &cases[active.get()].years;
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
            Some(view! {
                <div class="chart__tooltip" style=tooltip_position(x, width)>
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
                    {row.total_real.map(|real| view! {
                        <p class="chart__tooltip-item">
                            <span class="legend__swatch" aria-hidden="true"></span>
                            "in heutiger Kaufkraft: " {format_chf(real)}
                        </p>
                    })}
                </div>
            })
        })
    };

    view! {
        <section class="card">
            <div class="chart-head">
                <div>
                    <h2>"Vermögensentwicklung"</h2>
                    <p class="muted">"Jahresendbestand pro Anlage, gestapelt (nominal)"</p>
                </div>
            </div>
            <p class="chart-case" aria-live="polite">
                {move || {
                    let scenario = Scenario::CASES[active.get()];
                    view! { <strong>{name(scenario)}</strong> ": " {description(scenario, retired())} }
                }}
            </p>
            <ul class="legend">{legend}</ul>
            <div class="chart" node_ref=container>
                <div class="chart__slides" node_ref=slides on:scroll=on_scroll>
                    {(0..Scenario::CASES.len()).map(|i| view! {
                        <div class="chart__slide">{move || chart(i)}</div>
                    }).collect_view()}
                </div>
                {tooltip}
            </div>
        </section>
    }
}

/// Keeps the slides of the cases (`.chart__slides`, one `.chart__slide` per case, `width` wide)
/// and the chosen case `active` together: swiping chooses a case, a case chosen elsewhere scrolls
/// to its slide. Returns the handler for the slides' scroll event.
pub fn follow_case(active: RwSignal<usize>, slides: NodeRef<Div>, width: Signal<f64>) -> impl Fn(leptos::ev::Event) + Copy {
    // The slide being scrolled to: on the way there, the slides passed are not chosen.
    let target = StoredValue::new(None::<usize>);
    // Starts at the base case, and stays at its case when the width changes.
    Effect::new(move |_| {
        width.track();
        if let Some(slides) = slides.get() {
            slides.set_scroll_left(active.get_untracked() as i32 * slides.client_width());
        }
    });
    let on_scroll = move |_: leptos::ev::Event| {
        let Some(slides) = slides.get_untracked() else { return };
        let slide_width = f64::from(slides.client_width());
        // While the width changes, the position still belongs to the old one.
        if slide_width <= 0.0 || (slide_width - width.get_untracked()).abs() > 1.0 {
            return;
        }
        let shown = (f64::from(slides.scroll_left()) / slide_width).round().max(0.0) as usize;
        match target.get_value() {
            Some(t) if t != shown => return,
            Some(_) => target.set_value(None),
            None => {}
        }
        if shown < Scenario::CASES.len() && shown != active.get_untracked() {
            active.set(shown);
        }
    };
    let show = move |index: usize| {
        if let Some(slides) = slides.get_untracked() {
            let options = ScrollToOptions::new();
            options.set_left(index as f64 * f64::from(slides.client_width()));
            let still =
                window().match_media("(prefers-reduced-motion: reduce)").ok().flatten().is_some_and(|q| q.matches());
            options.set_behavior(if still { ScrollBehavior::Auto } else { ScrollBehavior::Smooth });
            slides.scroll_to_with_scroll_to_options(&options);
        }
    };

    // A case chosen here or in another chart: scroll to it. Not at the start, the effect above places it.
    Effect::new(move |previous: Option<()>| {
        let index = active.get();
        if previous.is_none() {
            return;
        }
        let Some(element) = slides.get_untracked() else { return };
        let slide_width = f64::from(element.client_width());
        let shown =
            if slide_width > 0.0 { (f64::from(element.scroll_left()) / slide_width).round() as usize } else { index };
        if shown != index {
            target.set_value(Some(index));
            show(index);
        }
    });

    on_scroll
}

/// The cases to choose from, once above the charts of the projection: the choice holds for all.
#[component]
pub fn CaseTabs(active: RwSignal<usize>) -> impl IntoView {
    let row = NodeRef::<Div>::new();
    slide_marker(move || row.get().map(Into::into), move || active.track());
    view! {
        <div class="tabs tabs--case" role="group" aria-label="Szenario der Diagramme" node_ref=row>
            {Scenario::CASES.into_iter().enumerate().map(|(i, scenario)| view! {
                <button type="button" class="tab" class:tab--active=move || active.get() == i
                    aria-pressed=move || (active.get() == i).to_string() on:click=move |_| active.set(i)>
                    {name(scenario).trim_end_matches(" Case")}
                </button>
            }).collect_view()}
        </div>
    }
}
