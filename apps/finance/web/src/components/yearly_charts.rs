//! What happens year by year, under «Projektion»: how much of the growth is saved and how
//! much earned, how the share of the goal develops, and in retirement who pays for the need.

use finanzapp_core::chart::{monotone_path, signed_ticks};
use finanzapp_core::{
    Drawdown, Projection, RowKind, Scenario, YearGrowth, halfway_year, quarter_years, returns_lead_from,
};
use leptos::html::Div;
use leptos::prelude::*;

use super::info::Info;
use super::scenarios::name;
use super::wealth_chart::{
    BOTTOM, CaseTabs, LEFT, RIGHT, TOP, follow_case, label_step, observe_width, tooltip_position,
};
use crate::browser::{format_chf, format_compact, format_percent, format_whole_percent};

const HEIGHT: f64 = 240.0;
/// The calm part of a stack, and the one it is about; the colours of the coverage bar.
const CALM: &str = "var(--series-neutral)";
const STRONG: &str = "var(--accent)";
const MISSING: &str = "var(--critical)";

/// One part of the bar of a year.
#[derive(Clone, PartialEq)]
struct Part {
    name: &'static str,
    color: &'static str,
    value: f64,
}

#[derive(Clone, PartialEq)]
struct Bar {
    year: i32,
    parts: Vec<Part>,
    /// The last lines of the tooltip.
    notes: Vec<String>,
}

/// Where values and years are drawn.
#[derive(Clone, Copy)]
struct Scale {
    width: f64,
    count: usize,
    low: f64,
    high: f64,
    /// Bars have a slot per year; the points of a curve reach both edges.
    slots: bool,
}

impl Scale {
    fn plot_width(self) -> f64 {
        self.width - LEFT - RIGHT
    }

    fn slot(self) -> f64 {
        let slots = if self.slots { self.count } else { self.count.saturating_sub(1) };
        self.plot_width() / slots.max(1) as f64
    }

    fn x(self, index: usize) -> f64 {
        if self.slots {
            LEFT + self.slot() * (index as f64 + 0.5)
        } else if self.count > 1 {
            LEFT + self.slot() * index as f64
        } else {
            LEFT + self.plot_width() / 2.0
        }
    }

    fn y(self, value: f64) -> f64 {
        TOP + (HEIGHT - TOP - BOTTOM) * (self.high - value) / (self.high - self.low)
    }

    fn index_at(self, x: f64) -> usize {
        let position = (x - LEFT) / self.slot() - if self.slots { 0.5 } else { 0.0 };
        position.round().clamp(0.0, self.count.saturating_sub(1) as f64) as usize
    }
}

/// Axes, year labels, the year pointed at and its tooltip, around what `draw` draws.
#[component]
fn YearFrame(
    #[prop(into)] label: String,
    years: Vec<i32>,
    ticks: Vec<f64>,
    /// The lowest value drawn: below 0 the chart ends there, a whole step for a small loss would waste the space.
    #[prop(default = 0.0)]
    lowest: f64,
    format_tick: fn(f64) -> String,
    slots: bool,
    draw: impl Fn(Scale) -> AnyView + Send + Sync + 'static,
    tooltip: impl Fn(usize) -> AnyView + Send + Sync + 'static,
) -> impl IntoView {
    let container = NodeRef::<Div>::new();
    let width = observe_width(container);
    let hover = RwSignal::new(None::<usize>);
    let count = years.len();
    let (low, high) = (lowest.clamp(ticks[0], 0.0), ticks[ticks.len() - 1]);
    let ticks: Vec<f64> = ticks.into_iter().filter(|tick| *tick >= low).collect();
    let scale = move || Scale { width: width.get().max(200.0), count, low, high, slots };

    let svg = move || {
        let scale = scale();
        let right = scale.width - RIGHT;
        let grid = ticks
            .iter()
            .map(|tick| {
                let y = scale.y(*tick);
                view! {
                    <line class="chart__grid" x1=LEFT x2=right y1=y y2=y></line>
                    <text class="chart__tick" x=LEFT - 8.0 y=y + 4.0 text-anchor="end">{format_tick(*tick)}</text>
                }
            })
            .collect_view();
        let labels = years
            .iter()
            .enumerate()
            .step_by(label_step(scale.plot_width(), count))
            .map(|(i, year)| {
                view! { <text class="chart__tick" x=scale.x(i) y=HEIGHT - 8.0 text-anchor="middle">{*year}</text> }
            })
            .collect_view();
        view! {
            <svg class="chart__svg" width=scale.width height=HEIGHT viewBox=format!("0 0 {} {HEIGHT}", scale.width)
                role="img" aria-label=label.clone()
                on:mousemove=move |ev| hover.set(Some(scale.index_at(f64::from(ev.offset_x()))))
                on:mouseleave=move |_| hover.set(None)>
                {grid}
                {move || hover.get().map(|i| view! {
                    <line class="chart__cursor" x1=scale.x(i) x2=scale.x(i) y1=TOP y2=HEIGHT - BOTTOM></line>
                })}
                {draw(scale)}
                <line class="chart__axis" x1=LEFT x2=right y1=scale.y(0.0) y2=scale.y(0.0)></line>
                {labels}
            </svg>
        }
    };
    let tip = move || {
        let index = hover.get()?;
        let scale = scale();
        let x = scale.x(index);
        Some(view! { <div class="chart__tooltip" style=tooltip_position(x, scale.width)>{tooltip(index)}</div> })
    };
    view! {
        <div class="chart" node_ref=container>
            {svg}
            {tip}
        </div>
    }
}

/// A piece of a bar from `from` to `to` (values), with a rounded end at `to` if it is the outermost.
fn piece(scale: Scale, index: usize, from: f64, to: f64, outermost: bool) -> String {
    let width = (scale.slot() * 0.72).clamp(2.0, 28.0);
    let (left, right) = (scale.x(index) - width / 2.0, scale.x(index) + width / 2.0);
    let (start, end) = (scale.y(from), scale.y(to));
    let round = if outermost { (width / 3.0).min(4.0).min((start - end).abs()) } else { 0.0 };
    // Towards the start of the bar: down for a piece above zero, up for one below.
    let back = if end < start { round } else { -round };
    format!(
        "M{left:.2},{start:.2}V{:.2}Q{left:.2},{end:.2},{:.2},{end:.2}H{:.2}Q{right:.2},{end:.2},{right:.2},{:.2}V{start:.2}Z",
        end + back,
        left + round,
        right - round,
        end + back,
    )
}

/// Bars per year, stacked from zero: parts above it upwards, negative ones downwards.
#[component]
fn StackedBars(#[prop(into)] label: String, bars: Vec<Bar>) -> impl IntoView {
    let reach = |bar: &Bar, sign: f64| bar.parts.iter().map(|p| (p.value * sign).max(0.0)).sum::<f64>();
    let highest = bars.iter().map(|b| reach(b, 1.0)).fold(0.0, f64::max);
    let lowest = -bars.iter().map(|b| reach(b, -1.0)).fold(0.0, f64::max);
    let mut legend: Vec<Part> = Vec::new();
    for part in bars.iter().flat_map(|b| &b.parts) {
        if part.value != 0.0 && !legend.iter().any(|l| l.name == part.name) {
            legend.push(part.clone());
        }
    }
    let years = bars.iter().map(|b| b.year).collect();
    let bars = StoredValue::new(bars);

    let draw = move |scale: Scale| {
        bars.with_value(|bars| {
            bars.iter()
                .enumerate()
                .map(|(i, bar)| {
                    let mut ends = [0.0, 0.0];
                    let visible: Vec<&Part> = bar.parts.iter().filter(|p| p.value != 0.0).collect();
                    visible
                        .iter()
                        .enumerate()
                        .map(|(k, part)| {
                            let below = part.value < 0.0;
                            let end = &mut ends[usize::from(below)];
                            let from = *end;
                            *end += part.value;
                            let outermost = !visible[k + 1..].iter().any(|p| (p.value < 0.0) == below);
                            view! { <path class="chart__bar" d=piece(scale, i, from, *end, outermost) style:fill=part.color></path> }
                        })
                        .collect_view()
                })
                .collect_view()
                .into_any()
        })
    };
    let tooltip = move |index: usize| {
        bars.with_value(|bars| {
            let bar = &bars[index];
            view! {
                <p class="chart__tooltip-title">{bar.year}</p>
                {bar.parts.iter().filter(|p| p.value != 0.0).map(|part| view! {
                    <p class="chart__tooltip-item">
                        <span class="legend__swatch" style:background=part.color aria-hidden="true"></span>
                        {part.name} ": " {format_chf(part.value)}
                    </p>
                }).collect_view()}
                {bar.notes.iter().enumerate().map(|(i, note)| view! { <p class:chart__tooltip-total=i == 0>{note.clone()}</p> }).collect_view()}
            }
            .into_any()
        })
    };
    view! {
        <ul class="legend">
            {legend.into_iter().map(|part| view! {
                <li><span class="legend__swatch" style:background=part.color aria-hidden="true"></span>{part.name}</li>
            }).collect_view()}
        </ul>
        <YearFrame label years ticks=signed_ticks(lowest, highest, 4) lowest format_tick=format_compact slots=true draw tooltip />
    }
}

/// How the wealth grows each year: what is paid in and what the returns bring; one per case.
#[component]
pub fn GrowthCard(cases: [Vec<YearGrowth>; 3], active: RwSignal<usize>) -> impl IntoView {
    // Without money there is nothing to grow.
    let any = cases.iter().flatten().any(|g| g.savings != 0.0 || g.returns != 0.0);
    let cases = StoredValue::new(cases);
    any.then(|| {
        view! {
            <section class="card">
                <div class="chart-head">
                    <h2>"Zuwachs pro Jahr" <Info about="Zuwachs pro Jahr">
                        "Um wie viel dein Vermögen im Jahr wächst, in Franken des jeweiligen Jahres. Vergangene Jahre rechnen mit "
                        "den Werten aus der Historie, ab dem laufenden Jahr gilt dein Plan. Verluste gehen nach unten."
                    </Info></h2>
                    <CaseTabs active />
                </div>
                <CaseSlides active slide=move |i| cases.with_value(|cases| growth_chart(&cases[i])) />
            </section>
        }
    })
}

/// The sentence and bars of [`GrowthCard`] for one case.
fn growth_chart(growth: &[YearGrowth]) -> AnyView {
    let forecast: Vec<&YearGrowth> = growth.iter().filter(|g| g.kind == RowKind::Forecast).collect();
    let sentence = forecast.first().map(|first| {
        if forecast.iter().all(|g| g.savings <= 0.0) {
            "Du zahlst nichts mehr ein: Der Zuwachs kommt allein aus der Rendite.".to_owned()
        } else {
            match returns_lead_from(growth) {
                Some(year) if year == first.year => "Die Rendite bringt schon jetzt mehr als dein Sparen.".to_owned(),
                Some(year) => format!("Ab {year} bringt die Rendite mehr als dein Sparen."),
                None => "Bis zur Pensionierung trägt dein Sparen mehr bei als die Rendite.".to_owned(),
            }
        }
    });
    let bars: Vec<Bar> = growth
        .iter()
        .map(|g| Bar {
            year: g.year,
            parts: vec![
                Part { name: "Sparen", color: CALM, value: g.savings },
                Part { name: "Rendite", color: STRONG, value: g.returns },
            ],
            notes: match g.savings_share() {
                Some(share) => vec![
                    format!("Zuwachs: {}", format_chf(g.savings + g.returns)),
                    format!("davon Sparen: {}", format_whole_percent(share)),
                ],
                None => vec![format!("Veränderung: {}", format_chf(g.savings + g.returns))],
            },
        })
        .collect();
    view! {
        {sentence.map(|s| view! { <p class="chart-case">{s}</p> })}
        <StackedBars label="Zuwachs pro Jahr, aufgeteilt in Sparen und Rendite" bars />
    }
    .into_any()
}

/// How much of the wealth at retirement would be reached without paying in any more, year by year;
/// one per case, each measured against its own wealth at retirement.
#[component]
pub fn GoalCard(cases: [Projection; 3], retirement_year: i32, active: RwSignal<usize>) -> impl IntoView {
    let shown = cases.iter().any(|p| p.target_wealth > 0.0 && p.rows.len() >= 2);
    let cases = StoredValue::new(cases);
    shown.then(|| {
        view! {
            <section class="card">
                <div class="chart-head">
                    <h2>"Weg zum Ziel" <Info about="Weg zum Ziel">
                        "Das Ziel ist dein Vermögen bei der Pensionierung nach Plan. Die Kurve zeigt für jedes Jahr, wie viel davon du "
                        "auch erreichst, wenn du danach nichts mehr einzahlst: Was schon da ist, bringt bis dahin weiter Rendite. "
                        "Darum zählt früh Gespartes mehr. Im Bear und Bull Case ist das Ziel, was du dort bei der Pensionierung hast."
                    </Info></h2>
                    <CaseTabs active />
                </div>
                <CaseSlides active slide=move |i| {
                    cases.with_value(|cases| goal_chart(cases[i].clone(), retirement_year, Scenario::CASES[i])).into_any()
                } />
            </section>
        }
    })
}

/// The sentence, curve and table of [`GoalCard`] for one case.
fn goal_chart(projection: Projection, retirement_year: i32, scenario: Scenario) -> Option<AnyView> {
    let half_year = halfway_year(&projection);
    let quarter_years = quarter_years(&projection);
    let Projection { rows, target_wealth } = projection;
    if target_wealth <= 0.0 || rows.len() < 2 {
        return None;
    }
    let now = rows.iter().position(|r| r.kind == RowKind::Estimate)?;
    let (year, progress) = (rows[now].year, rows[now].goal_progress);
    let years = rows.iter().map(|r| r.year).collect();
    let highest = rows.iter().map(|r| r.goal_progress).fold(1.0, f64::max);
    let ticks = signed_ticks(0.0, highest, 4);
    let points: Vec<f64> = rows.iter().map(|r| r.goal_progress.max(0.0)).collect();
    let position = |year: Option<i32>| rows.iter().position(|r| Some(r.year) == year);
    let half = position(half_year);
    // The points named in the curve, the most telling first: it keeps its name when two are too close.
    let marks: Vec<(usize, &'static str)> = [
        (half, "Halbzeit"),
        (quarter_years.and_then(|(q, _)| position(Some(q))), "¼ der Zeit"),
        (quarter_years.and_then(|(_, tq)| position(Some(tq))), "¾ der Zeit"),
    ]
    .into_iter()
    .filter_map(|(i, name)| Some((i?, name)))
    .collect();
    let last = rows.len() - 1;
    // The years to stop paying in that are worth a line below the curve, with what they stand for.
    let mut stops = vec![(now, "dieses Jahr".to_owned())];
    if let Some((q, tq)) = quarter_years {
        stops.extend(position(Some(q)).map(|i| (i, "nach einem Viertel der Zeit".to_owned())));
        stops.extend(position(Some(tq)).map(|i| (i, "nach drei Vierteln der Zeit".to_owned())));
    }
    stops.extend(half.map(|i| (i, "Halbzeit".to_owned())));
    if last > now {
        stops.push((last, "bis zur Pensionierung".to_owned()));
    }
    stops.sort_by_key(|(i, _)| *i);
    let stop_rows = stops
        .into_iter()
        .map(|(i, meaning)| {
            view! {
                <tr>
                    <td>"Ende " {rows[i].year} <span class="cell-detail">{meaning}</span></td>
                    <td class="num strong">{format_whole_percent(rows[i].goal_progress)}</td>
                </tr>
            }
        })
        .collect_view();
    let chart_years: Vec<i32> = rows.iter().map(|r| r.year).collect();
    let rows = StoredValue::new(rows);

    let draw = move |scale: Scale| {
        let curve: Vec<(f64, f64)> = points.iter().enumerate().map(|(i, v)| (scale.x(i), scale.y(*v))).collect();
        let line = monotone_path(&curve, true);
        let zero = scale.y(0.0);
        let area = format!("{line}L{:.2},{zero:.2}L{:.2},{zero:.2}Z", curve[curve.len() - 1].0, curve[0].0);
        let (x, y) = curve[now];
        // Each mark is named on its left above the curve, without room there on its right below. A mark
        // too close to this year's point or to one named before keeps only a small point.
        let mut named = vec![x];
        let mark_views = marks
            .iter()
            .map(|&(i, name)| {
                let (x, y) = curve[i];
                if named.iter().any(|n| (x - n).abs() <= 90.0) {
                    return view! { <circle class="chart__goal-quarter" cx=x cy=y r="3.5"></circle> }.into_any();
                }
                named.push(x);
                let (anchor, dx, dy) = if x > LEFT + 90.0 { ("end", -10.0, -8.0) } else { ("start", 10.0, 36.0) };
                view! {
                    <circle class="chart__goal-point" cx=x cy=y r="5"></circle>
                    <text class="chart__goal-name" x=x + dx y=y + dy - 16.0 text-anchor=anchor>{name}</text>
                    <text class="chart__goal-label" x=x + dx y=y + dy text-anchor=anchor>
                        {format!("{}: {}", chart_years[i], format_whole_percent(points[i]))}
                    </text>
                }
                .into_any()
            })
            .collect_view();
        // Below the curve, which rises to the right, but above the axis; left of the point if there is no room.
        let (anchor, dx) = if x > scale.width * 0.7 { ("end", -4.0) } else { ("start", 12.0) };
        let dy = (zero - y - 5.0).min(20.0);
        // Half the goal, named at the right end, where the curve is usually well above it.
        let half_goal = scale.y(0.5);
        view! {
            <line class="chart__goal-half" x1=LEFT x2=scale.width - RIGHT y1=half_goal y2=half_goal></line>
            <text class="chart__goal-half-label" x=scale.width - RIGHT - 4.0 y=half_goal - 6.0 text-anchor="end">
                "Hälfte des Ziels"
            </text>
            <path d=area class="chart__goal-area"></path>
            <path d=line class="chart__goal-line"></path>
            {mark_views}
            <circle class="chart__goal-point" cx=x cy=y r="5"></circle>
            <text class="chart__goal-label" x=x + dx y=y + dy text-anchor=anchor>
                {format!("{year}: {}", format_whole_percent(progress))}
            </text>
        }
        .into_any()
    };
    let tooltip = move |index: usize| {
        rows.with_value(|rows| {
            let row = &rows[index];
            view! {
                <p class="chart__tooltip-title">"Ende " {row.year}</p>
                <p class="chart__tooltip-item">"Anteil am Ziel: " {format_percent(row.goal_progress)}</p>
                {(index > 0).then(|| view! {
                    <p class="chart__tooltip-item">
                        "Beitrag des Jahres: " {if row.goal_share < 0.0 { "" } else { "+" }} {format_percent(row.goal_share)}
                    </p>
                })}
            }
            .into_any()
        })
    };
    let opening = match scenario {
        Scenario::Base => "Dein Ziel sind ".to_owned(),
        _ => format!("Im {} sind dein Ziel ", name(scenario)),
    };
    Some(view! {
        <p class="chart-case">
            {opening} <strong>{format_chf(target_wealth)}</strong> " bei der Pensionierung " {retirement_year}
            ". Die Kurve zeigt, wie viel davon du auch erreichst, wenn du schon früher mit Einzahlen aufhörst."
        </p>
        <YearFrame label="Anteil am Ziel pro Jahr" years ticks format_tick=format_percent slots=false draw tooltip />
        <table class="table goal-stops">
            <thead><tr><th>"Du zahlst ein bis"</th><th class="num">"So viel vom Ziel"</th></tr></thead>
            <tbody>{stop_rows}</tbody>
        </table>
    }
    .into_any())
}

/// In retirement: who pays for the need each year, the pensions or the wealth.
#[component]
pub fn NeedCard(drawdown: Drawdown) -> impl IntoView {
    // The current year only counts the months to come, its bar would look like a cheap year.
    let bars: Vec<Bar> = drawdown
        .rows
        .iter()
        .filter(|r| r.kind == RowKind::Forecast)
        .filter_map(|r| {
            let f = r.flows?;
            Some(Bar {
                year: r.year,
                parts: vec![
                    Part { name: "AHV + PK", color: CALM, value: f.pensions.min(f.need) },
                    Part { name: "Aus dem Vermögen", color: STRONG, value: f.withdrawal },
                    Part { name: "Es fehlt", color: MISSING, value: f.shortfall },
                ],
                notes: vec![format!("Bedarf: {}", format_chf(f.need)), format!("Alter {}", r.age)],
            })
        })
        .collect();
    let first = drawdown.rows.iter().find(|r| r.kind == RowKind::Forecast)?;
    let flows = first.flows.filter(|f| f.need > 0.0)?;
    let sentence = if flows.pensions >= flows.need {
        format!("{} decken die Renten den ganzen Bedarf.", first.year)
    } else {
        let share = format_whole_percent(flows.pensions / flows.need);
        format!("{} decken die Renten {share} des Bedarfs, der Rest muss aus dem Vermögen kommen.", first.year)
    };
    Some(view! {
        <section class="card">
            <h2>"Bedarf pro Jahr" <Info about="Bedarf pro Jahr">
                "Wovon du im Jahr lebst, in Franken des jeweiligen Jahres. Bedarf und AHV steigen mit der Inflation, die "
                "PK-Rente nicht: Darum kommt mit der Zeit mehr aus dem Vermögen."
            </Info></h2>
            <p class="chart-case">{sentence}</p>
            <StackedBars label="Bedarf pro Jahr, gedeckt aus Renten und Vermögen" bars />
        </section>
    })
}

/// One slide per case to swipe through, following the case chosen in all charts.
#[component]
fn CaseSlides(active: RwSignal<usize>, slide: impl Fn(usize) -> AnyView + 'static) -> impl IntoView {
    let slides = NodeRef::<Div>::new();
    let width = observe_width(slides);
    let on_scroll = follow_case(active, slides, width.into());
    view! {
        <div class="chart__slides" node_ref=slides on:scroll=on_scroll>
            {(0..Scenario::CASES.len()).map(|i| view! { <div class="chart__slide">{slide(i)}</div> }).collect_view()}
        </div>
    }
}
