//! What happens year by year, under «Projektion»: how much of the growth is saved and how
//! much earned, how the share of the goal develops, and in retirement who pays for the need.

use finanzapp_core::chart::{monotone_path, signed_ticks};
use finanzapp_core::wealth_tax::WealthTaxYear;
use finanzapp_core::{
    Drawdown, Projection, RowKind, Scenario, YearGrowth, halfway_year, quarter_years, returns_lead_from,
};
use leptos::html::Div;
use leptos::prelude::*;
use spaces_core::lang::tr;
use spaces_core::trf;

use spaces_web::outside::forget_on_tap_outside;
use spaces_web::slides::follow_slides;

use super::info::Info;
use super::scenarios::name;
use super::wealth_chart::{BOTTOM, LEFT, RIGHT, TOP, label_step, observe_width, tooltip_position};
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
pub struct Scale {
    pub(super) width: f64,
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

    pub(super) fn x(self, index: usize) -> f64 {
        if self.slots {
            LEFT + self.slot() * (index as f64 + 0.5)
        } else if self.count > 1 {
            LEFT + self.slot() * index as f64
        } else {
            LEFT + self.plot_width() / 2.0
        }
    }

    pub(super) fn y(self, value: f64) -> f64 {
        TOP + (HEIGHT - TOP - BOTTOM) * (self.high - value) / (self.high - self.low)
    }

    fn index_at(self, x: f64) -> usize {
        let position = (x - LEFT) / self.slot() - if self.slots { 0.5 } else { 0.0 };
        position.round().clamp(0.0, self.count.saturating_sub(1) as f64) as usize
    }
}

/// Axes, year labels, the year pointed at and its tooltip, around what `draw` draws.
#[component]
pub(super) fn YearFrame(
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
    forget_on_tap_outside(hover, move || container.get_untracked().map(Into::into));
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
pub(super) fn piece(scale: Scale, index: usize, from: f64, to: f64, outermost: bool) -> String {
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
fn StackedBars(
    #[prop(into)] label: String,
    bars: Vec<Bar>,
    /// Every bar has only one part, named by the title: no legend.
    #[prop(optional)]
    single: bool,
) -> impl IntoView {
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
        {(!single).then(|| view! {
            <ul class="legend">
                {legend.into_iter().map(|part| view! {
                    <li><span class="legend__swatch" style:background=part.color aria-hidden="true"></span>{part.name}</li>
                }).collect_view()}
            </ul>
        })}
        <YearFrame label years ticks=signed_ticks(lowest, highest, 4) lowest format_tick=format_compact slots=true draw tooltip />
    }
}

/// Which case a chart shows; it is chosen above all charts.
#[component]
pub(super) fn CaseName(active: RwSignal<usize>) -> impl IntoView {
    view! { <p class="muted" aria-live="polite">{move || name(Scenario::CASES[active.get()])}</p> }
}

/// How the wealth grows each year: what is paid in and what the returns bring; one per case.
#[component]
pub fn GrowthCard(cases: [Vec<YearGrowth>; Scenario::CASES.len()], active: RwSignal<usize>) -> impl IntoView {
    // Without money there is nothing to grow.
    let any = cases.iter().flatten().any(|g| g.savings != 0.0 || g.returns != 0.0);
    let cases = StoredValue::new(cases);
    any.then(|| {
        view! {
            <section class="card">
                <div class="chart-head">
                    <h2>{tr("Zuwachs pro Jahr", "Growth per year")} <Info about=tr("Zuwachs pro Jahr", "Growth per year")>
                        {tr("Um wie viel dein Vermögen im Jahr wächst, in Franken des jeweiligen Jahres. Vergangene Jahre rechnen mit ", "How much your wealth grows in a year, in francs of that year. Past years use the values from the history; ")}
                        {tr("den Werten aus der Historie, ab dem laufenden Jahr gilt dein Plan. Verluste gehen nach unten.", "from the current year on your plan applies. Losses point downwards.")}
                    </Info></h2>
                    <CaseName active />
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
        if forecast.iter().all(|g| g.savings == 0.0 && g.returns == 0.0) {
            tr(
                "Du zahlst nichts mehr ein, und ohne Rendite wächst dein Vermögen nicht.",
                "You no longer pay anything in, and without a return your wealth does not grow.",
            )
            .to_owned()
        } else if forecast.iter().all(|g| g.savings <= 0.0) {
            tr(
                "Du zahlst nichts mehr ein: Der Zuwachs kommt allein aus der Rendite.",
                "You no longer pay anything in: the growth comes from the return alone.",
            )
            .to_owned()
        } else {
            match returns_lead_from(growth) {
                Some(year) if year == first.year => tr(
                    "Die Rendite bringt schon jetzt mehr als dein Sparen.",
                    "The return already brings more than your savings.",
                )
                .to_owned(),
                Some(year) => trf!(
                    "Ab {year} bringt die Rendite mehr als dein Sparen.",
                    "From {year} the return brings more than your savings."
                ),
                None => tr(
                    "Bis zur Pensionierung trägt dein Sparen mehr bei als die Rendite.",
                    "Until retirement your savings add more than the return.",
                )
                .to_owned(),
            }
        }
    });
    let bars: Vec<Bar> = growth
        .iter()
        .map(|g| Bar {
            year: g.year,
            parts: vec![
                Part { name: tr("Sparen", "Savings"), color: CALM, value: g.savings },
                Part { name: tr("Rendite", "Return"), color: STRONG, value: g.returns },
            ],
            notes: match g.savings_share() {
                Some(share) => vec![
                    trf!("Zuwachs: {}", "Growth: {}", format_chf(g.savings + g.returns)),
                    trf!("davon Sparen: {}", "of which savings: {}", format_whole_percent(share)),
                ],
                None => vec![trf!("Veränderung: {}", "Change: {}", format_chf(g.savings + g.returns))],
            },
        })
        .collect();
    view! {
        {sentence.map(|s| view! { <p class="chart-case">{s}</p> })}
        <StackedBars label=tr("Zuwachs pro Jahr, aufgeteilt in Sparen und Rendite", "Growth per year, split into savings and return") bars />
    }
    .into_any()
}

/// The tax on wealth of every year until retirement; one chart per case.
#[component]
pub fn WealthTaxCard(
    cases: [Vec<WealthTaxYear>; Scenario::CASES.len()],
    /// The canton it is calculated for; None: the average of all.
    canton: Option<&'static str>,
    /// Out of the wealth, so that the projection deducts it, and not out of the salary.
    deducted: bool,
    active: RwSignal<usize>,
) -> impl IntoView {
    let any = cases.iter().flatten().any(|y| y.taxed > 0.0);
    let cases = StoredValue::new(cases);
    any.then(|| {
        view! {
            <section class="card">
                <div class="chart-head">
                    <h2>{tr("Vermögenssteuer pro Jahr", "Wealth tax per year")} <Info about=tr("Vermögenssteuer pro Jahr", "Wealth tax per year")>
                        {tr("Die Steuer auf dein Vermögen am Ende jedes Jahres, in Franken des jeweiligen Jahres. Die Säule 3a ist steuerfrei, bis du sie beziehst. ", "The tax on your wealth at the end of every year, in francs of that year. The pillar 3a is tax-free until you draw it. ")}
                        {tr("Gerechnet wird mit den Steuern 2026 im Hauptort des Kantons, für Alleinstehende ohne Kirchensteuer. ", "It uses the taxes of 2026 in the capital of the canton, for single people without church tax. ")}
                        {tr("Die Stufen steigen mit der Inflation. Schulden und Liegenschaften kennt die App nicht.", "The brackets rise with inflation. The app does not know about debts and property.")}
                    </Info></h2>
                    <CaseName active />
                </div>
                <CaseSlides active slide=move |i| cases.with_value(|cases| wealth_tax_chart(&cases[i])) />
                <p class="muted chart-note">
                    {match canton {
                        Some(canton) => trf!("Kanton {canton}. ", "Canton {canton}. "),
                        None => tr("Durchschnitt aller Kantone. ", "Average of all cantons. ").to_owned(),
                    }}
                    {if deducted {
                        tr("Die App zieht die Steuer ab nächstem Jahr von deinem Vermögen ab. Beides änderst du unter «Plan».", "The app deducts the tax from your wealth from next year on. You change both under “Plan”.")
                    } else {
                        tr("Du zahlst sie aus dem Lohn, darum zieht die App sie nicht vom Vermögen ab. Beides änderst du unter «Plan».", "You pay it out of your salary, so the app does not deduct it from your wealth. You change both under “Plan”.")
                    }}
                </p>
            </section>
        }
    })
}

/// The sentence and bars of [`WealthTaxCard`] for one case.
fn wealth_tax_chart(years: &[WealthTaxYear]) -> AnyView {
    let all = years.iter().map(|y| y.tax_real).sum::<f64>();
    let (Some(first), Some(last)) = (years.first(), years.last()) else { return ().into_any() };
    if all < 1.0 {
        return view! {
            <p class="chart-case">{tr("Bis zur Pensionierung fällt keine Vermögenssteuer an: Dein steuerbares Vermögen bleibt unter dem Freibetrag.", "No wealth tax is due until retirement: your taxable wealth stays below the allowance.")}</p>
        }
        .into_any();
    }
    let sentence = if years.len() == 1 {
        trf!("{} sind es rund {}.", "In {} it is about {}.", first.year, format_chf(first.tax))
    } else {
        trf!(
            "{} sind es rund {}, {} rund {}. Zusammen macht das {} in heutiger Kaufkraft.",
            "In {} it is about {}, in {} about {}. Together that is {} in today's purchasing power.",
            first.year,
            format_chf(first.tax),
            last.year,
            format_chf(last.tax),
            format_chf(all)
        )
    };
    let bars: Vec<Bar> = years
        .iter()
        .map(|y| Bar {
            year: y.year,
            parts: vec![Part { name: tr("Vermögenssteuer", "Wealth tax"), color: STRONG, value: y.tax }],
            notes: vec![
                trf!("in heutiger Kaufkraft: {}", "in today's purchasing power: {}", format_chf(y.tax_real)),
                trf!("auf {} ohne Säule 3a", "on {} without pillar 3a", format_chf(y.taxed)),
            ],
        })
        .collect();
    view! {
        <p class="chart-case">{sentence}</p>
        <StackedBars label=tr("Vermögenssteuer pro Jahr bis zur Pensionierung", "Wealth tax per year until retirement") bars single=true />
    }
    .into_any()
}

/// How much of the wealth at retirement would be reached without paying in any more, year by year;
/// one per case, each measured against its own wealth at retirement.
#[component]
pub fn GoalCard(
    cases: [Projection; Scenario::CASES.len()],
    retirement_year: i32,
    active: RwSignal<usize>,
) -> impl IntoView {
    let shown = cases.iter().any(|p| p.target_wealth > 0.0 && p.rows.len() >= 2);
    let cases = StoredValue::new(cases);
    shown.then(|| {
        view! {
            <section class="card">
                <div class="chart-head">
                    <h2>{tr("Weg zum Ziel", "Way to the goal")} <Info about=tr("Weg zum Ziel", "Way to the goal")>
                        {tr("Das Ziel ist dein Vermögen bei der Pensionierung nach Plan. Die Kurve zeigt für jedes Jahr, wie viel davon du ", "The goal is your wealth at retirement according to the plan. For every year the curve shows how much of it you ")}
                        {tr("auch erreichst, wenn du danach nichts mehr einzahlst: Was schon da ist, bringt bis dahin weiter Rendite. ", "reach even if you pay in nothing after that: what is already there keeps bringing a return until then. ")}
                        {tr("Darum zählt früh Gespartes mehr. In den anderen Szenarien ist das Ziel, was du dort bei der Pensionierung hast.", "That is why early savings count for more. In the other scenarios the goal is what you have there at retirement.")}
                    </Info></h2>
                    <CaseName active />
                </div>
                <CaseSlides active slide=move |i| {
                    cases.with_value(|cases| goal_chart(cases[i].clone(), retirement_year, Scenario::CASES[i])).into_any()
                } />
            </section>
        }
    })
}

/// How much text the points of the goal curve have room for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Naming {
    /// «¼ der Zeit» and «2033: 54%».
    Long,
    /// «¼ · 2033» and «54%», on phones.
    Short,
    /// «¼» and «54%»: the years do not fit and are listed below the curve.
    Tiny,
}

impl Naming {
    /// For points at these places from left to right: every text stands left of its point
    /// and must end before the one to its left.
    fn for_points(places: &[f64]) -> Self {
        let gap = places.windows(2).map(|pair| pair[1] - pair[0]).fold(f64::INFINITY, f64::min);
        if gap > 90.0 {
            Self::Long
        } else if gap >= 48.0 {
            Self::Short
        } else {
            Self::Tiny
        }
    }
}

/// A point named in the goal curve.
#[derive(Clone, Copy)]
struct Mark {
    index: usize,
    long: &'static str,
    short: &'static str,
}

/// The sentence and curve of [`GoalCard`] for one case, with a table if the curve has no room for all names.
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
    let quarters = quarter_years.map_or((None, None), |(q, tq)| (position(Some(q)), position(Some(tq))));
    // The points named in the curve, from left to right.
    let marks: Vec<Mark> = [
        (quarters.0, tr("¼ der Zeit", "¼ of the time"), "¼"),
        (half, tr("Halbzeit", "Halfway"), "½"),
        (quarters.1, tr("¾ der Zeit", "¾ of the time"), "¾"),
    ]
    .into_iter()
    .filter_map(|(index, long, short)| Some(Mark { index: index?, long, short }))
    .collect();
    let container = NodeRef::<Div>::new();
    let width = observe_width(container);
    let count = rows.len();
    let places: Vec<usize> = std::iter::once(now).chain(marks.iter().map(|m| m.index)).collect();
    let naming_at = move |scale: Scale| Naming::for_points(&places.iter().map(|i| scale.x(*i)).collect::<Vec<_>>());
    let naming = {
        let naming_at = naming_at.clone();
        Memo::new(move |_| naming_at(Scale { width: width.get().max(200.0), count, low: 0.0, high: 1.0, slots: false }))
    };
    let last = rows.len() - 1;
    // The years to stop paying in that are worth a line below the curve, with what they stand for.
    let mut stops = vec![(now, tr("dieses Jahr", "this year").to_owned())];
    if let Some((q, tq)) = quarter_years {
        stops.extend(
            position(Some(q)).map(|i| (i, tr("nach einem Viertel der Zeit", "after a quarter of the time").to_owned())),
        );
        stops.extend(
            position(Some(tq))
                .map(|i| (i, tr("nach drei Vierteln der Zeit", "after three quarters of the time").to_owned())),
        );
    }
    stops.extend(half.map(|i| (i, tr("Halbzeit", "halfway").to_owned())));
    if last > now {
        stops.push((last, tr("bis zur Pensionierung", "until retirement").to_owned()));
    }
    stops.sort_by_key(|(i, _)| *i);
    let stop_rows = StoredValue::new(
        stops
            .into_iter()
            .map(|(i, meaning)| (rows[i].year, meaning, format_whole_percent(rows[i].goal_progress)))
            .collect::<Vec<_>>(),
    );
    let stop_row = |(year, meaning, share): &(i32, String, String)| {
        view! {
            <tr>
                <td>{tr("Ende ", "End of ")} {*year} <span class="cell-detail">{meaning.clone()}</span></td>
                <td class="num strong">{share.clone()}</td>
            </tr>
        }
    };
    let has_marks = !marks.is_empty();
    let chart_years: Vec<i32> = rows.iter().map(|r| r.year).collect();
    let rows = StoredValue::new(rows);

    let draw = move |scale: Scale| {
        let curve: Vec<(f64, f64)> = points.iter().enumerate().map(|(i, v)| (scale.x(i), scale.y(*v))).collect();
        let line = monotone_path(&curve, true);
        let zero = scale.y(0.0);
        let area = format!("{line}L{:.2},{zero:.2}L{:.2},{zero:.2}Z", curve[curve.len() - 1].0, curve[0].0);
        let (x, y) = curve[now];
        let naming = naming_at(scale);
        // Each mark is named on its left above the curve, or on its right below it where the chart ends above.
        let mark_views = marks
            .iter()
            .map(|mark| {
                let (x, y) = curve[mark.index];
                let (year, share) = (chart_years[mark.index], format_whole_percent(points[mark.index]));
                let (title, value) = match naming {
                    Naming::Long => (mark.long.to_owned(), format!("{year}: {share}")),
                    Naming::Short => (format!("{} · {year}", mark.short), share),
                    Naming::Tiny => (mark.short.to_owned(), share),
                };
                let (anchor, dx, dy) = if y >= TOP + 28.0 { ("end", -7.0, -8.0) } else { ("start", 8.0, 36.0) };
                view! {
                    <circle class="chart__goal-point" cx=x cy=y r="5"></circle>
                    <text class="chart__goal-name" x=x + dx y=y + dy - 16.0 text-anchor=anchor>{title}</text>
                    <text class="chart__goal-label" x=x + dx y=y + dy text-anchor=anchor>{value}</text>
                }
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
                {tr("Hälfte des Ziels", "Half of the goal")}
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
                <p class="chart__tooltip-title">{tr("Ende ", "End of ")} {row.year}</p>
                <p class="chart__tooltip-item">{tr("Anteil am Ziel: ", "Share of the goal: ")} {format_percent(row.goal_progress)}</p>
                {(index > 0).then(|| view! {
                    <p class="chart__tooltip-item">
                        {tr("Beitrag des Jahres: ", "Contribution of the year: ")} {if row.goal_share < 0.0 { "" } else { "+" }} {format_percent(row.goal_share)}
                    </p>
                })}
            }
            .into_any()
        })
    };
    let opening = match scenario {
        Scenario::Base => tr("Dein Ziel sind ", "Your goal is ").to_owned(),
        Scenario::SavingOnly => tr("Ohne anzulegen sind dein Ziel ", "Without investing your goal is ").to_owned(),
        _ => trf!("Im {} sind dein Ziel ", "In the {} your goal is ", name(scenario)),
    };
    Some(view! {
        <p class="chart-case">
            {opening} <strong>{format_chf(target_wealth)}</strong> {tr(" bei der Pensionierung ", " at retirement in ")} {retirement_year}
            {tr(". Die Kurve zeigt, wie viel davon du auch erreichst, wenn du schon früher mit Einzahlen aufhörst.", ". The curve shows how much of it you reach even if you stop paying in earlier.")}
            {move || (has_marks && naming.get() != Naming::Long)
                .then_some(tr(" ¼, ½ und ¾ stehen für die Zeit bis zur Pensionierung.", " ¼, ½ and ¾ stand for the time until retirement."))}
        </p>
        <div node_ref=container>
            <YearFrame label=tr("Anteil am Ziel pro Jahr", "Share of the goal per year") years ticks format_tick=format_percent slots=false draw tooltip />
        </div>
        <Show when=move || naming.get() == Naming::Tiny>
            <table class="table goal-stops">
                <thead><tr><th>{tr("Du zahlst ein bis", "You pay in until")}</th><th class="num">{tr("So viel vom Ziel", "Share of the goal")}</th></tr></thead>
                <tbody>{stop_rows.with_value(|stops| stops.iter().map(stop_row).collect_view())}</tbody>
            </table>
        </Show>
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
                    Part { name: tr("AHV + PK", "AHV + PK"), color: CALM, value: f.pensions.min(f.need) },
                    Part { name: tr("Aus dem Vermögen", "From your wealth"), color: STRONG, value: f.withdrawal },
                    Part { name: tr("Es fehlt", "Missing"), color: MISSING, value: f.shortfall },
                ],
                notes: vec![trf!("Bedarf: {}", "Needed: {}", format_chf(f.need)), trf!("Alter {}", "Age {}", r.age)],
            })
        })
        .collect();
    let first = drawdown.rows.iter().find(|r| r.kind == RowKind::Forecast)?;
    let flows = first.flows.filter(|f| f.need > 0.0)?;
    let sentence = if flows.pensions >= flows.need {
        trf!("{} decken die Renten den ganzen Bedarf.", "In {}, the pensions cover everything you need.", first.year)
    } else {
        let share = format_whole_percent(flows.pensions / flows.need);
        trf!(
            "{} decken die Renten {share} des Bedarfs, der Rest muss aus dem Vermögen kommen.",
            "In {}, the pensions cover {share} of what you need; the rest has to come from your wealth.",
            first.year
        )
    };
    Some(view! {
        <section class="card">
            <h2>{tr("Wovon du lebst", "What you live on")} <Info about=tr("Wovon du lebst", "What you live on")>
                {tr("Renten und Entnahme pro Jahr, in Franken des jeweiligen Jahres. Die AHV steigt mit der Inflation, die ", "Pensions and withdrawal per year, in francs of that year. The AHV (state pension) rises with inflation, the ")}
                {tr("PK-Rente nicht. ", "pension from the pension fund (PK) does not. ")}
                {if drawdown.withdrawal_stays_same {
                    tr("Aus dem Vermögen kommt jedes Jahr gleich viel.", "The same amount comes from your wealth every year.")
                } else {
                    tr("Damit du dir gleich viel leisten kannst, kommt mit der Zeit mehr aus dem Vermögen.", "So that you can afford the same, more comes from your wealth over time.")
                }}
            </Info></h2>
            <p class="chart-case">{sentence}</p>
            <StackedBars label=tr("Bedarf pro Jahr, gedeckt aus Renten und Vermögen", "What you need per year, covered by pensions and wealth") bars />
        </section>
    })
}

/// One slide per case to swipe through, following the case chosen in all charts.
#[component]
pub(super) fn CaseSlides(active: RwSignal<usize>, slide: impl Fn(usize) -> AnyView + 'static) -> impl IntoView {
    let slides = NodeRef::<Div>::new();
    let width = observe_width(slides);
    let on_scroll = follow_slides(active, Scenario::CASES.len(), slides, width.into());
    view! {
        <div class="slides" node_ref=slides on:scroll=on_scroll>
            {(0..Scenario::CASES.len()).map(|i| view! { <div class="slide">{slide(i)}</div> }).collect_view()}
        </div>
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The places of now, ¼, ½ and ¾ in a chart of this width over 28 years, after `past` years of history.
    fn naming(width: f64, past: usize) -> Naming {
        let scale = Scale { width, count: past + 29, low: 0.0, high: 1.0, slots: false };
        Naming::for_points(&[0, 7, 14, 21].map(|i| scale.x(past + i)))
    }

    #[test]
    fn the_goal_curve_names_its_points_as_long_as_there_is_room() {
        assert_eq!(naming(720.0, 2), Naming::Long);
        assert_eq!(naming(321.0, 2), Naming::Short);
        assert_eq!(naming(306.0, 2), Naming::Short);
        assert_eq!(naming(266.0, 2), Naming::Tiny);
        // One point alone has all the room.
        assert_eq!(Naming::for_points(&[64.0]), Naming::Long);
    }
}
