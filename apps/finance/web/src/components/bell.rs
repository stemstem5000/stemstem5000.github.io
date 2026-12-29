//! All runs of the plan as a bell curve, at the top of «Risiko»: what could be lived on per
//! month in each of them, or how much wealth there is at retirement.

use finanzapp_core::chart::density;
use finanzapp_core::{FinancialPlan, Likelihood, RUN_CHOICES, all_runs, set_runs, share_at_least};
use leptos::html::Div;
use leptos::prelude::*;
use spaces_core::lang::tr;
use spaces_core::trf;
use spaces_web::outside::forget_on_tap_outside;

use super::scenarios::Switch;
use super::wealth_chart::{observe_width, tooltip_position};
use crate::browser::{format_amount, format_chf, format_compact, format_whole_percent, store_setting};

/// Where the device keeps the number of runs.
pub const RUNS_SETTING: &str = "finanzapp:runs";

const HEIGHT: f64 = 210.0;
/// Room for the label of the line above the curve.
const TOP: f64 = 26.0;
const BOTTOM: f64 = 26.0;
const SIDE: f64 = 6.0;
const POINTS: usize = 121;
/// The share of the runs left out at the ends, so that the edges are not empty.
const LEFT_OUT: f64 = 0.02;
/// What to compare with the plan, in percent of what it needs.
const STEPS: [u32; 5] = [90, 95, 100, 105, 110];
/// The same if even the lowest of them is not nearly certain.
const WIDE_STEPS: [u32; 5] = [80, 90, 100, 110, 120];
/// The share of the runs that counts as nearly certain.
const NEARLY_CERTAIN: f64 = 0.95;
/// Lines closer together than this would be one thick line.
const LINE_GAP: f64 = 5.0;
/// Room a label below the axis needs.
const LABEL_WIDTH: f64 = 58.0;

/// One of the two curves, ready to be drawn.
#[derive(Clone, PartialEq)]
struct Bell {
    /// Sorted.
    amounts: Vec<f64>,
    curve: Vec<(f64, f64)>,
    mark: f64,
    mark_label: String,
    /// The areas from left to right: up to where, and their class.
    areas: Vec<(f64, &'static str)>,
    /// Swatch and text.
    legend: Vec<(&'static str, String)>,
    wealth: bool,
    steps: Vec<Step>,
    /// How much of the need is nearly certain, in words.
    certain: Option<String>,
}

/// A little less or more than the plan needs.
#[derive(Clone, PartialEq)]
struct Step {
    percent: u32,
    amount: f64,
    /// The share of the runs in which the money lasts with it.
    lasts: f64,
}

impl Bell {
    /// The curve over an axis on which every doubling is equally wide: gains multiply, so only
    /// there it is a bell. None if all runs end the same, as without anything that fluctuates.
    fn curve_of(amounts: &[f64], mark: f64) -> Option<Vec<(f64, f64)>> {
        let last = amounts.len().checked_sub(1)?;
        let at = |share: f64| amounts[(last as f64 * share) as usize];
        let (low, middle, high) = (at(LEFT_OUT), at(0.5), at(1.0 - LEFT_OUT));
        if high - low < middle * 0.01 || middle < 1.0 || mark < 1.0 {
            return None;
        }
        // As far to the left as to the right, so that the middle of the runs is in the middle.
        // At most to a fiftieth: there is no zero on this axis.
        let reach =
            (high / middle).max(middle / low.max(middle / 50.0)).max(1.1 * mark / middle).max(1.1 * middle / mark);
        let (from, to) = (middle / reach, middle * reach);
        let logs: Vec<f64> = amounts.iter().map(|amount| amount.max(0.01).ln()).collect();
        let curve = density(&logs, from.ln(), to.ln(), POINTS);
        (!curve.is_empty()).then(|| curve.into_iter().map(|(log, height)| (log.exp(), height)).collect())
    }

    /// Per month, with what the plan needs as the line: right of it the money lasts.
    fn per_month(amounts: Vec<f64>, need: f64, likely: &Likelihood) -> Option<Self> {
        let curve = Self::curve_of(&amounts, need)?;
        let (lasts, short) = (format_whole_percent(likely.lasts), format_whole_percent(1.0 - likely.lasts));
        let is_certain = share_at_least(&amounts, need * f64::from(STEPS[0]) / 100.0) >= NEARLY_CERTAIN;
        let steps = if is_certain { STEPS } else { WIDE_STEPS }.map(|percent| {
            let amount = need * f64::from(percent) / 100.0;
            let lasts = if percent == 100 { likely.lasts } else { share_at_least(&amounts, amount) };
            Step { percent, amount, lasts }
        });
        // Rounded down, so that it is never less than this share of the runs.
        let least = amounts[((1.0 - NEARLY_CERTAIN) * amounts.len() as f64) as usize];
        let percent = (least / need * 100.0).floor();
        let (nearly, amount) = (format_whole_percent(NEARLY_CERTAIN), format_chf((least / 10.0).floor() * 10.0));
        let certain = if likely.retirement_age.is_some() {
            trf!(
                "In {lasts} der Verläufe hast du deinen ganzen Bedarf. In {nearly} hast du mindestens {percent}% davon, also {amount} pro Monat.",
                "In {lasts} of the courses you have all you need. In {nearly} you have at least {percent}% of it, which is {amount} per month."
            )
        } else {
            trf!(
                "In {lasts} der Verläufe reicht deine ganze Entnahme. In {nearly} kannst du mindestens {percent}% davon entnehmen, also {amount} pro Monat.",
                "In {lasts} of the courses your whole withdrawal lasts. In {nearly} you can withdraw at least {percent}% of it, which is {amount} per month."
            )
        };
        Some(Self {
            certain: Some(certain),
            steps: steps.to_vec(),
            curve,
            amounts,
            mark: need,
            mark_label: trf!("Dein Plan: {}", "Your plan: {}", format_chf(need)),
            areas: vec![(need, "bell__area bell__area--short"), (f64::INFINITY, "bell__area bell__area--good")],
            legend: vec![
                ("short", trf!("reicht nicht: {short}", "does not last: {short}")),
                ("good", trf!("reicht: {lasts}", "lasts: {lasts}")),
            ],
            wealth: false,
        })
    }

    /// The wealth at retirement, with the middle as the line and 8 of 10 runs in colour.
    fn wealth(amounts: Vec<f64>, likely: &Likelihood) -> Option<Self> {
        let range = likely.at_retirement?;
        let curve = Self::curve_of(&amounts, range.middle)?;
        let rough = |amount: f64| format_chf((amount / 1000.0).round() * 1000.0);
        let (low, high) = (rough(range.low), rough(range.high));
        Some(Self {
            certain: None,
            steps: Vec::new(),
            curve,
            amounts,
            mark: range.middle,
            mark_label: trf!("Mitte: {}", "Middle: {}", rough(range.middle)),
            areas: vec![
                (range.low, "bell__area"),
                (range.high, "bell__area bell__area--usual"),
                (f64::INFINITY, "bell__area"),
            ],
            legend: vec![("usual", trf!("8 von 10 Verläufen: {low} bis {high}", "8 of 10 courses: {low} to {high}"))],
            wealth: true,
        })
    }

    fn bounds(&self) -> (f64, f64) {
        (self.curve[0].0, self.curve[self.curve.len() - 1].0)
    }

    /// The height of the curve anywhere between its points.
    fn height_at(&self, amount: f64) -> f64 {
        let next = self.curve.partition_point(|(x, _)| *x < amount).clamp(1, self.curve.len() - 1);
        let ((x0, y0), (x1, y1)) = (self.curve[next - 1], self.curve[next]);
        y0 + (y1 - y0) * ((amount - x0) / (x1 - x0)).clamp(0.0, 1.0)
    }

    fn format_tick(&self, amount: f64) -> String {
        if self.wealth { format_compact(amount) } else { format_amount(amount) }
    }

    fn tooltip(&self, amount: f64) -> AnyView {
        let share = format_whole_percent(share_at_least(&self.amounts, amount));
        let title = if self.wealth {
            trf!("{} oder mehr", "{} or more", format_chf((amount / 1000.0).round() * 1000.0))
        } else {
            trf!("{} pro Monat oder mehr", "{} per month or more", format_chf((amount / 10.0).round() * 10.0))
        };
        view! {
            <p class="chart__tooltip-title">{title}</p>
            <p>{trf!("in {share} der Verläufe", "in {share} of the courses")}</p>
        }
        .into_any()
    }
}

#[component]
fn BellChart(bell: Bell) -> impl IntoView {
    let container = NodeRef::<Div>::new();
    let width = observe_width(container);
    let hover = RwSignal::new(None::<usize>);
    forget_on_tap_outside(hover, move || container.get_untracked().map(Into::into));
    let label = std::iter::once(bell.mark_label.clone())
        .chain(bell.legend.iter().map(|(_, text)| text.clone()))
        .collect::<Vec<_>>()
        .join(", ");
    let legend = bell
        .legend
        .iter()
        .map(|(kind, text)| {
            view! {
                <li><span class=format!("legend__swatch legend__swatch--{kind}") aria-hidden="true"></span>{text.clone()}</li>
            }
        })
        .collect_view();
    let steps = (!bell.steps.is_empty()).then(|| {
        let columns = bell.steps.iter().map(|step| {
            view! {
                <li class:bell__plan=step.percent == 100>
                    <span>{format!("{}%", step.percent)}</span>
                    <span>{format_amount(step.amount)}</span>
                    <strong>{format_whole_percent(step.lasts)}</strong>
                </li>
            }
        });
        let columns = columns.collect_view();
        view! {
            <p class="likely__text bell__text">{tr("Etwas weniger oder mehr als dein Plan (100%): Betrag pro Monat und wie oft das Geld reicht.", "A little less or more than your plan (100%): amount per month and how often the money lasts.")}</p>
            <ul class="bell__steps">{columns}</ul>
        }
    });
    let certain = bell.certain.clone().map(|text| view! { <p class="bell__certain">{text}</p> });
    let bell = StoredValue::new(bell);
    let (from, to) = bell.with_value(Bell::bounds);
    let width = move || width.get().max(200.0);
    let x = move |amount: f64| SIDE + (width() - 2.0 * SIDE) * (amount / from).ln() / (to / from).ln();
    let amount_at = move |point: usize| from * (to / from).powf(point as f64 / (POINTS - 1) as f64);
    let floor = HEIGHT - BOTTOM;

    let svg = move || {
        bell.with_value(|bell| {
            let highest = bell.curve.iter().map(|(_, height)| *height).fold(0.0, f64::max);
            let y = |height: f64| floor - (floor - TOP) * height / highest;
            let point = |(amount, height): (f64, f64)| format!("{:.2},{:.2}", x(amount), y(height));
            let mut start = from;
            let areas = bell
                .areas
                .iter()
                .map(|(end, class)| {
                    let (left, right) = (start, end.clamp(from, to));
                    start = right;
                    let inside = bell.curve.iter().copied().filter(|(amount, _)| *amount > left && *amount < right);
                    let edge = |amount| (amount, bell.height_at(amount));
                    let top = std::iter::once(edge(left)).chain(inside).chain([edge(right)]).map(point);
                    let top = top.collect::<Vec<_>>().join("L");
                    view! { <path class=*class d=format!("M{:.2},{floor}L{top}L{:.2},{floor}Z", x(left), x(right))></path> }
                })
                .collect_view();
            let line = bell.curve.iter().copied().map(point).collect::<Vec<_>>().join("L");
            // Round amounts as far as there is room, but none cut off at the edges.
            let mut free_from = LABEL_WIDTH / 2.0;
            let ticks = (0..9)
                .flat_map(|power| [1.0, 2.0, 5.0].map(|digit| digit * 10_f64.powi(power)))
                .filter(|tick| {
                    let place = x(*tick);
                    let fits = place >= free_from && place <= width() - LABEL_WIDTH / 2.0;
                    if fits {
                        free_from = place + LABEL_WIDTH;
                    }
                    fits
                })
                .map(|tick| {
                    view! { <text class="chart__tick" x=x(tick) y=HEIGHT - 8.0 text-anchor="middle">{bell.format_tick(tick)}</text> }
                })
                .collect_view();
            let mark = x(bell.mark);
            let has_room = bell.steps.windows(2).all(|pair| x(pair[1].amount) - x(pair[0].amount) >= LINE_GAP);
            let lines = bell
                .steps
                .iter()
                .filter(|step| has_room && step.percent != 100)
                .map(|step| {
                    let (place, top) = (x(step.amount), y(bell.height_at(step.amount)));
                    view! { <line class="bell__step" x1=place x2=place y1=top y2=floor></line> }
                })
                .collect_view();
            let (anchor, label_x) = match mark / width() {
                ..0.35 => ("start", mark - 1.0),
                0.65.. => ("end", mark + 1.0),
                _ => ("middle", mark),
            };
            view! {
                <svg class="chart__svg" width=width() height=HEIGHT viewBox=format!("0 0 {} {HEIGHT}", width())
                    role="img" aria-label=label.clone()
                    on:mousemove=move |ev| {
                        let share = (f64::from(ev.offset_x()) - SIDE) / (width() - 2.0 * SIDE);
                        hover.set(Some((share.clamp(0.0, 1.0) * (POINTS - 1) as f64).round() as usize));
                    }
                    on:mouseleave=move |_| hover.set(None)>
                    {areas}
                    <path class="bell__line" d=format!("M{line}")></path>
                    <line class="chart__axis" x1=SIDE x2=width() - SIDE y1=floor y2=floor></line>
                    {move || hover.get().map(amount_at).map(|amount| view! {
                        <line class="chart__cursor" x1=x(amount) x2=x(amount) y1=TOP y2=floor></line>
                    })}
                    {lines}
                    <line class="bell__mark" x1=mark x2=mark y1=TOP - 6.0 y2=floor></line>
                    <text class="bell__label" x=label_x y=TOP - 12.0 text-anchor=anchor>{bell.mark_label.clone()}</text>
                    {ticks}
                </svg>
            }
        })
    };
    let tip = move || {
        let amount = amount_at(hover.get()?);
        let tooltip = bell.with_value(|bell| bell.tooltip(amount));
        Some(view! { <div class="chart__tooltip" style=tooltip_position(x(amount), width())>{tooltip}</div> })
    };
    view! {
        <div class="chart" node_ref=container>{svg} {tip}</div>
        <ul class="legend">{legend}</ul>
        {certain}
        {steps}
    }
}

/// The curve with the choice of what it shows and of how many runs it is made.
#[component]
pub fn BellCurve(
    plan: FinancialPlan,
    likely: Likelihood,
    runs: RwSignal<usize>,
    /// While working: the wealth at retirement instead of the amount per month.
    shows_wealth: RwSignal<bool>,
) -> impl IntoView {
    let all = all_runs(&plan, crate::browser::today())?;
    // In retirement what is taken from the wealth, as it is entered there.
    let pensions = if likely.retirement_age.is_none() { likely.pensions_monthly } else { 0.0 };
    let monthly = all.monthly.iter().map(|amount| (amount - pensions).max(0.0)).collect();
    let per_month = Bell::per_month(monthly, (likely.need_monthly - pensions).max(0.0), &likely);
    let wealth = all.at_retirement.and_then(|amounts| Bell::wealth(amounts, &likely));
    let bells = StoredValue::new((per_month?, wealth));
    let has_wealth = bells.with_value(|(_, wealth)| wealth.is_some());
    let showing = move || has_wealth && shows_wealth.get();

    let switch = likely.retirement_age.filter(|_| has_wealth).map(|age| {
        let options = vec![tr("Pro Monat", "Per month").to_owned(), trf!("Vermögen mit {age}", "Wealth at {age}")];
        view! {
            <Switch label=tr("Was die Kurve zeigt", "What the curve shows") options wide=true
                active=Signal::derive(move || usize::from(shows_wealth.get())) on_choose=move |i| shows_wealth.set(i == 1) />
        }
    });
    let retired = likely.retirement_age.is_none();
    let until_age = likely.until_age;
    let text = move || {
        if showing() {
            tr("So viel Vermögen hast du bei der Pensionierung, in heutiger Kaufkraft. Je höher die Kurve, desto mehr Verläufe enden dort.", "This is how much wealth you have at retirement, in today's purchasing power. The higher the curve, the more courses end there.").to_owned()
        } else if retired {
            trf!(
                "So viel könntest du pro Monat entnehmen, damit es bis {until_age} reicht. Je höher die Kurve, desto mehr Verläufe enden dort.",
                "This much you could withdraw per month so that it lasts until {until_age}. The higher the curve, the more courses end there."
            )
        } else {
            trf!(
                "Von so viel könntest du im Alter pro Monat leben, damit es bis {until_age} reicht, mit AHV und PK. Je höher die Kurve, desto mehr Verläufe enden dort.",
                "This much you could live on per month in retirement so that it lasts until {until_age}, with AHV and PK. The higher the curve, the more courses end there."
            )
        }
    };
    let chart = move || {
        let bell = bells.with_value(|(per_month, wealth)| {
            if showing() { wealth.clone() } else { None }.unwrap_or_else(|| per_month.clone())
        });
        view! { <BellChart bell /> }
    };
    let choose = move |i: usize| {
        if let Some(chosen) = RUN_CHOICES.get(i) {
            store_setting(RUNS_SETTING, &chosen.to_string());
            set_runs(*chosen);
            runs.set(*chosen);
        }
    };
    Some(view! {
        <div class="bell">
            {switch}
            <p class="likely__text bell__text">{text}</p>
            {chart}
            <p class="muted likely__note">{tr("Zur Skala: Jede Verdoppelung ist gleich breit. Rechts liegen die Beträge also viel weiter auseinander als links.", "About the scale: every doubling is equally wide. So the amounts are much further apart on the right than on the left.")}</p>
            <div class="bell__runs">
                <span>{tr("Durchgespielte Verläufe", "Courses run through")}</span>
                <Switch label=tr("Durchgespielte Verläufe", "Courses run through")
                    options=RUN_CHOICES.map(|n| format_amount(n as f64)).to_vec()
                    active=Signal::derive(move || RUN_CHOICES.iter().position(|n| *n == runs.get()).unwrap_or(0))
                    on_choose=choose />
            </div>
        </div>
    })
}
