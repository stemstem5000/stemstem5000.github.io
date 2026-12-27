//! Chart card with the flow diagram (Sankey) and a donut side by side, to swipe through or
//! to choose by tab, both drawn as SVG.

use budget_core::donut::{Ring, segments};
use budget_core::sankey::{Margin, SankeyOptions, layout, leaf_count};
use budget_core::{BudgetSummary, Figures, Flow, FlowNode, FlowNodeKind, without_items};
use leptos::html::Div;
use leptos::prelude::*;
use spaces_core::lang::tr;
use spaces_web::outside::forget_on_tap_outside;
use spaces_web::slides::Slides;
use spaces_web::tabs::slide_marker;
use wasm_bindgen::JsCast;
use wasm_bindgen::closure::Closure;
use web_sys::{ResizeObserver, ResizeObserverEntry};

use super::overview::{Period, category_color};
use crate::browser::{format_chf, format_percent, load_setting, store_setting};

#[derive(Clone, Copy)]
struct ViewInfo {
    /// How the choice is stored.
    key: &'static str,
    label: &'static str,
    title: &'static str,
    subtitle: fn(Period) -> &'static str,
}

/// In the order they stand side by side.
fn views() -> [ViewInfo; 2] {
    [
        ViewInfo {
            key: "flow",
            label: tr("Fluss", "Flow"),
            title: tr("Flussdiagramm", "Flow diagram"),
            subtitle: |period| match period {
                Period::Month => tr("Wohin dein Einkommen jeden Monat fliesst", "Where your income goes every month"),
                Period::Year => tr("Wohin dein Einkommen in einem Jahr fliesst", "Where your income goes in a year"),
            },
        },
        ViewInfo {
            key: "pie",
            label: tr("Torte", "Pie"),
            title: tr("Verteilung", "Distribution"),
            subtitle: |period| match period {
                Period::Month => tr(
                    "Anteil der Kategorien am Einkommen pro Monat",
                    "Share of the categories in your income per month",
                ),
                Period::Year => {
                    tr("Anteil der Kategorien am Einkommen pro Jahr", "Share of the categories in your income per year")
                }
            },
        },
    ]
}

/// Only a display preference, so it is kept in the browser rather than in the budget file.
const STORAGE_KEY: &str = "budget-app:chart-view";

#[component]
pub fn BudgetChart(#[prop(into)] figures: Signal<Figures>, #[prop(into)] period: Signal<Period>) -> impl IntoView {
    let stored = load_setting(STORAGE_KEY);
    let active = RwSignal::new(views().iter().position(|v| Some(v.key) == stored.as_deref()).unwrap_or(0));
    let current = move || views()[active.get()];
    // Chosen by tab or by swiping.
    Effect::new(move |previous: Option<usize>| {
        let index = active.get();
        if previous.is_some_and(|p| p != index) {
            store_setting(STORAGE_KEY, views()[index].key);
        }
        index
    });
    let view_row = NodeRef::<Div>::new();
    slide_marker(move || view_row.get().map(Into::into), move || active.track());
    let flow = Signal::derive(move || figures.with(|f| f.flow.clone()));
    let summary = Signal::derive(move || figures.with(|f| f.summary.clone()));
    let is_empty = Memo::new(move |_| figures.with(|f| f.flow.links.is_empty()));

    view! {
        <section class="card">
            <div class="card__head">
                <div>
                    <h2>{move || current().title}</h2>
                    <p class="muted">{move || (current().subtitle)(period.get())}</p>
                </div>
                <div class="tabs" role="radiogroup" aria-label=tr("Diagrammart", "Type of chart") node_ref=view_row>
                    {views().iter().enumerate().map(|(i, v)| view! {
                        <button type="button" role="radio" aria-checked=move || (active.get() == i).to_string()
                            class="tab" class:tab--active=move || active.get() == i on:click=move |_| active.set(i)>
                            {v.label}
                        </button>
                    }).collect_view()}
                </div>
            </div>
            {move || if is_empty.get() {
                view! {
                    <p class="empty">{tr("Trage unter «Plan» ein Einkommen und Kategorien ein, dann erscheint hier das Diagramm.", "Enter an income and categories under “Plan”, and the chart will appear here.")}</p>
                }.into_any()
            } else {
                let chart = move |i: usize| match i {
                    0 => view! { <FlowChart flow /> }.into_any(),
                    _ => view! { <PieChart summary /> }.into_any(),
                };
                view! { <Slides active count=views().len() slide=chart /> }.into_any()
            }}
        </section>
    }
}

// ---------------------------------------------------------------------------
// Flow diagram

const NODE_WIDTH: f64 = 10.0;
const ROW_HEIGHT: f64 = 46.0;
const MIN_HEIGHT: f64 = 320.0;
/// Below this width, the diagram shows categories only. The full diagram
/// needs about this much room for three columns plus labels; it never scrolls.
const COMPACT_BELOW: f64 = 700.0;

fn node_color(node: &FlowNode) -> String {
    match node.kind {
        FlowNodeKind::Income | FlowNodeKind::Hub => "var(--income)".to_owned(),
        FlowNodeKind::Unassigned => "var(--series-neutral)".to_owned(),
        FlowNodeKind::Deficit => "var(--critical)".to_owned(),
        FlowNodeKind::Category | FlowNodeKind::Item => category_color(node.category_index.unwrap_or(0)),
    }
}

/// Width of an element, kept up to date with a ResizeObserver; None until measured.
fn observe_width(container: NodeRef<Div>) -> RwSignal<Option<f64>> {
    let width = RwSignal::new(None);
    let observer = StoredValue::new_local(None::<(ResizeObserver, Closure<dyn Fn(js_sys::Array)>)>);
    Effect::new(move |_| {
        let Some(element) = container.get() else { return };
        width.set(Some(f64::from(element.client_width())));
        let callback = Closure::<dyn Fn(js_sys::Array)>::new(move |entries: js_sys::Array| {
            if let Ok(entry) = entries.get(0).dyn_into::<ResizeObserverEntry>() {
                width.try_set(Some(entry.content_rect().width()));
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

fn flow_svg(full: &Flow, width: f64) -> impl IntoView + use<> {
    let compact = width < COMPACT_BELOW;
    let flow = if compact { without_items(full) } else { full.clone() };
    let height = (if compact { 260.0 } else { MIN_HEIGHT }).max(leaf_count(&flow) as f64 * ROW_HEIGHT);
    let margin = if compact {
        Margin { top: 16.0, right: 120.0, bottom: 28.0, left: 4.0 }
    } else {
        Margin { top: 16.0, right: 170.0, bottom: 28.0, left: 130.0 }
    };
    let options = SankeyOptions {
        width,
        height,
        margin,
        node_width: NODE_WIDTH,
        node_padding: if compact { 24.0 } else { 30.0 },
        iterations: 64,
    };
    let geometry = layout(&flow, &options);

    let bands = geometry
        .bands
        .iter()
        .map(|band| {
            view! {
                <path d=band.path() fill="none" style:stroke=node_color(&flow.nodes[band.target])
                    stroke-opacity="0.28" stroke-width=band.width.max(1.0)></path>
            }
        })
        .collect_view();

    let nodes = flow
        .nodes
        .iter()
        .zip(&geometry.nodes)
        .map(|(node, b)| {
            // Compact: every label sits right of its node; sources are labelled near their top edge.
            let is_source = matches!(node.kind, FlowNodeKind::Income | FlowNodeKind::Deficit);
            let label_left = is_source && !compact;
            let text_x = if label_left { b.x - 8.0 } else { b.x + b.width + 8.0 };
            let center_y = if compact && is_source { b.y + (b.height / 2.0).min(18.0) } else { b.y + b.height / 2.0 };
            let anchor = if label_left { "end" } else { "start" };
            view! {
                <g>
                    <rect x=b.x y=b.y width=b.width height=b.height.max(1.0) rx="2" style:fill=node_color(node)></rect>
                    <text x=text_x y=center_y - 1.0 text-anchor=anchor class="flow__label">{node.name.clone()}</text>
                    <text x=text_x y=center_y + 13.0 text-anchor=anchor class="flow__value">{format_chf(node.value)}</text>
                </g>
            }
        })
        .collect_view();

    let has_items = full.nodes.iter().any(|n| n.kind == FlowNodeKind::Item);
    view! {
        <div class="flow">
            <svg width=width height=height viewBox=format!("0 0 {width} {height}") role="img"
                aria-label=tr("Flussdiagramm: Einkommen, Kategorien und Positionen", "Flow diagram: income, categories and items")>
                {bands}
                {nodes}
            </svg>
        </div>
        {(compact && has_items).then(|| view! {
            <p class="flow__note">{tr("Die einzelnen Positionen findest du in der Tabelle unten.", "You will find the individual items in the table below.")}</p>
        })}
    }
}

/// Sankey diagram: where the income goes.
#[component]
fn FlowChart(flow: Signal<Flow>) -> impl IntoView {
    let container = NodeRef::<Div>::new();
    let width = observe_width(container);
    view! {
        <div class="flow-container" node_ref=container>
            {move || width.get().filter(|w| *w > 0.0).map(|w| flow.with(|f| flow_svg(f, w)))}
        </div>
    }
}

// ---------------------------------------------------------------------------
// Donut

const PIE_SIZE: f64 = 300.0;

#[derive(Clone, PartialEq)]
struct Slice {
    name: String,
    value: f64,
    color: String,
}

fn slices_for(summary: &BudgetSummary) -> Vec<Slice> {
    let mut slices: Vec<Slice> = summary
        .categories
        .iter()
        .enumerate()
        .filter(|(_, c)| c.total > 0.0)
        .map(|(index, c)| Slice { name: c.name.clone(), value: c.total, color: category_color(index) })
        .collect();
    if summary.unassigned > 0.0 {
        slices.push(Slice {
            name: tr("Nicht verteilt", "Not allocated").to_owned(),
            value: summary.unassigned,
            color: "var(--series-neutral)".to_owned(),
        });
    }
    slices
}

/// Donut of the categories as share of income.
#[component]
fn PieChart(summary: Signal<BudgetSummary>) -> impl IntoView {
    let hover = RwSignal::new(None::<usize>);
    // The slices only: a tap into the middle shows the income again.
    let ring = NodeRef::<leptos::svg::G>::new();
    forget_on_tap_outside(hover, move || ring.get_untracked().map(Into::into));
    move || {
        let s = summary.get();
        if s.unassigned < 0.0 {
            return view! {
                <p class="empty">
                    {tr("Es ist ", "You have allocated ")} {format_chf(-s.unassigned)} {tr(" mehr verteilt als eingenommen – mehr als 100 % lassen sich nicht als ", " more than you earn – more than 100 % cannot be shown as a ")}
                    {tr("Torte zeigen. Das Flussdiagramm zeigt den Fehlbetrag.", "pie. The flow diagram shows the shortfall.")}
                </p>
            }
            .into_any();
        }
        let slices = slices_for(&s);
        let radius = PIE_SIZE / 2.0;
        let shape = Ring {
            center_x: radius,
            center_y: radius,
            inner_radius: radius * 0.62,
            outer_radius: radius * 0.96,
            padding_degrees: 1.0,
        };
        let values: Vec<f64> = slices.iter().map(|slice| slice.value).collect();
        let income = s.income;
        let share = move |value: f64| format_percent(value / income);
        let paths = segments(&values, &shape)
            .into_iter()
            .zip(slices.clone())
            .enumerate()
            .map(|(index, (d, slice))| {
                view! {
                    <path d=d fill-rule="evenodd" style:fill=slice.color style:stroke="var(--surface-1)" stroke-width="2"
                        class="pie__slice" class:pie__slice--dimmed=move || hover.get().is_some_and(|h| h != index)
                        on:mouseenter=move |_| hover.set(Some(index)) on:mouseleave=move |_| hover.set(None)>
                        <title>{format!("{}: {} · {}", slice.name, format_chf(slice.value), share(slice.value))}</title>
                    </path>
                }
            })
            .collect_view();
        let center_slices = slices.clone();
        let center = move || match hover.get().and_then(|i| center_slices.get(i).cloned()) {
            Some(slice) => view! {
                <span class="pie__center-label">{slice.name}</span>
                <span class="pie__center-value">{format_chf(slice.value)}</span>
                <span class="pie__center-label">{share(slice.value)}</span>
            }
            .into_any(),
            None => view! {
                <span class="pie__center-label">{tr("Einkommen", "Income")}</span>
                <span class="pie__center-value">{format_chf(income)}</span>
            }
            .into_any(),
        };
        let legend = slices
            .into_iter()
            .map(|slice| {
                view! {
                    <li>
                        <span class="legend__swatch" style:background=slice.color aria-hidden="true"></span>
                        <span class="pie__legend-name">{slice.name}</span>
                        <span class="pie__legend-value">{format_chf(slice.value)}</span>
                        <span class="pie__legend-share">{share(slice.value)}</span>
                    </li>
                }
            })
            .collect_view();
        view! {
            <div class="pie">
                <div class="pie__chart">
                    <svg class="pie__svg" viewBox=format!("0 0 {PIE_SIZE} {PIE_SIZE}") height=PIE_SIZE role="img"
                        aria-label=tr("Anteil der Kategorien am Einkommen", "Share of the categories in your income")>
                        <g node_ref=ring>{paths}</g>
                    </svg>
                    <div class="pie__center" aria-hidden="true">{center}</div>
                </div>
                <ul class="pie__legend">{legend}</ul>
            </div>
        }
        .into_any()
    }
}
