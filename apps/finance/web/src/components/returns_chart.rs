//! The charts under «Rendite»: the return of each year, and what each investment
//! brought on average beside what the plan assumes.

use finanzapp_core::chart::signed_ticks;
use finanzapp_core::{AssetPerformance, Performance, PerformanceSummary, shown_name};
use leptos::prelude::*;
use spaces_core::lang::tr;
use spaces_core::trf;

use super::wealth_chart::{LEFT, RIGHT};
use super::yearly_charts::{Scale, YearFrame, piece};
use crate::browser::{format_chf, format_percent};

const GAIN: &str = "var(--accent)";
const LOSS: &str = "var(--critical)";

fn color(rate: f64) -> &'static str {
    if rate < 0.0 { LOSS } else { GAIN }
}

fn has_rates(summary: &PerformanceSummary) -> bool {
    summary.years.iter().any(|y| y.rate.is_some_and(|rate| rate != 0.0))
}

/// The return of each year as bars, for everything together or the investment chosen in `shown`.
#[component]
pub fn YearlyReturns(performance: Performance, shown: RwSignal<Option<String>>) -> impl IntoView {
    let Performance { running_year, assets, total, .. } = performance;
    let assets: Vec<AssetPerformance> = assets.into_iter().filter(|a| has_rates(&a.summary)).collect();
    has_rates(&total).then(|| {
        let choice = (assets.len() > 1).then(|| {
            let options = assets
                .iter()
                .map(|a| {
                    let id = a.asset_id.clone();
                    view! {
                        <option value=a.asset_id.clone() selected=move || shown.get().as_ref() == Some(&id)>
                            {shown_name(&a.name).to_owned()}
                        </option>
                    }
                })
                .collect_view();
            view! {
                <select class="returns-choice" aria-label=tr("Anlage im Diagramm", "Investment in the chart")
                    on:change=move |ev| shown.set(Some(event_target_value(&ev)).filter(|id| !id.is_empty()))>
                    <option value="" selected=move || shown.get().is_none()>{tr("Alles zusammen", "Everything together")}</option>
                    {options}
                </select>
            }
        });
        let chart = move || {
            // An investment that was removed meanwhile falls back to the total.
            let id = shown.get();
            let summary = assets.iter().find(|a| Some(&a.asset_id) == id.as_ref()).map_or(&total, |a| &a.summary);
            bars(summary.clone(), running_year)
        };
        view! {
            <div class="chart-head">
                <h3>{tr("Rendite pro Jahr", "Return per year")}</h3>
                {choice}
            </div>
            {chart}
        }
    })
}

fn bars(summary: PerformanceSummary, running_year: Option<i32>) -> impl IntoView {
    let PerformanceSummary { years, average_rate, .. } = summary;
    let rates = || years.iter().filter_map(|y| y.rate).chain(average_rate);
    let (lowest, highest) = (rates().fold(0.0, f64::min), rates().fold(0.0, f64::max));
    let labels = years.iter().map(|y| y.year).collect();
    let is_running = move |year: i32| Some(year) == running_year;
    let any_running = years.iter().any(|y| is_running(y.year) && y.rate.is_some());
    let years = StoredValue::new(years);

    let draw = move |scale: Scale| {
        let bars = years.with_value(|years| {
            years
                .iter()
                .enumerate()
                .filter_map(|(i, y)| Some((i, y.year, y.rate.filter(|rate| *rate != 0.0)?)))
                .map(|(i, year, rate)| {
                    view! {
                        <path class="chart__bar" class:chart__bar--running=is_running(year)
                            d=piece(scale, i, 0.0, rate, true) style:fill=color(rate)></path>
                    }
                })
                .collect_view()
        });
        let average = average_rate.map(|rate| {
            let y = scale.y(rate);
            view! { <line class="chart__average" x1=LEFT x2=scale.width - RIGHT y1=y y2=y></line> }
        });
        view! { {bars} {average} }.into_any()
    };
    let tooltip = move |index: usize| {
        years.with_value(|years| {
            let y = &years[index];
            let title =
                if is_running(y.year) { trf!("{} bisher", "{} so far", y.year) } else { y.year.to_string() };
            view! {
                <p class="chart__tooltip-title">{title}</p>
                <p>{tr("Rendite: ", "Return: ")} {y.rate.map_or("–".to_owned(), format_percent)}</p>
                <p>{if y.gain < 0.0 { tr("Verlust: ", "Loss: ") } else { tr("Gewinn: ", "Gain: ") }} {format_chf(y.gain.abs())}</p>
                <p>{tr("Eingezahlt: ", "Paid in: ")} {format_chf(y.contributions)}</p>
            }
            .into_any()
        })
    };
    let label =
        tr("Rendite pro Jahr in Prozent, mit dem Durchschnitt", "Return per year in per cent, with the average");
    view! {
        <ul class="legend">
            {average_rate.map(|rate| view! {
                <li><span class="legend__line" aria-hidden="true"></span>{trf!("Durchschnitt {}", "Average {}", format_percent(rate))}</li>
            })}
            {any_running.then(|| view! {
                <li><span class="legend__swatch legend__swatch--running" aria-hidden="true"></span>{tr("laufendes Jahr, bis heute", "current year, up to today")}</li>
            })}
        </ul>
        <YearFrame label years=labels ticks=signed_ticks(lowest, highest, 4) lowest format_tick=format_percent slots=true draw tooltip />
    }
}

/// The average return of each investment as a bar, with a mark at what the plan assumes.
#[component]
pub fn AgainstAssumption(assets: Vec<AssetPerformance>) -> impl IntoView {
    let rows: Vec<(String, f64, f64)> = assets
        .iter()
        .filter_map(|a| Some((shown_name(&a.name).to_owned(), a.summary.average_rate?, a.expected_return)))
        .collect();
    let values = || rows.iter().flat_map(|(_, actual, assumed)| [*actual, *assumed]);
    let (low, high) = (values().fold(0.0, f64::min), values().fold(0.0, f64::max));
    (high > low).then(|| {
        let place = move |value: f64| (value - low) / (high - low) * 100.0;
        view! {
            <h3>{tr("Erzielt und angenommen", "Achieved and assumed")}</h3>
            <ul class="legend">
                <li><span class="legend__swatch" style:background=GAIN aria-hidden="true"></span>{tr("Ø Rendite p.a.", "Ø return per year")}</li>
                <li><span class="legend__mark" aria-hidden="true"></span>{tr("Annahme im Plan", "Assumed in the plan")}</li>
            </ul>
            <ul class="against">
                {rows.into_iter().map(|(name, actual, assumed)| {
                    let (from, to) = (place(actual.min(0.0)), place(actual.max(0.0)));
                    view! {
                        <li>
                            <span>{name}</span>
                            <span class="against__values">
                                <strong>{format_percent(actual)}</strong>
                                {trf!(" · Annahme {}", " · assumed {}", format_percent(assumed))}
                            </span>
                            <span class="against__track" aria-hidden="true">
                                <span style:left=format!("{from:.2}%") style:width=format!("{:.2}%", to - from) style:background=color(actual)></span>
                                <i style:left=format!("{:.2}%", place(assumed))></i>
                            </span>
                        </li>
                    }
                }).collect_view()}
            </ul>
        }
    })
}
