//! All runs of the plan as a bell curve, at the top of «Risiko»: what could be lived on per
//! month in each of them, or how much wealth there is at retirement.

use finanzapp_core::chart::{CentredScale, density};
use finanzapp_core::{
    FinancialPlan, Likelihood, NEARLY_CERTAIN, Scenario, SteadyEnd, all_runs, saving_withdrawal_rate, share_at_least,
    steady_ends,
};
use leptos::html::Div;
use leptos::prelude::*;
use spaces_core::lang::tr;
use spaces_core::trf;
use spaces_web::outside::forget_on_tap_outside;

use super::likelihood::age_chart;
use super::scenarios::{Switch, short_name};
use super::wealth_chart::{observe_width, tooltip_position};
use crate::browser::{format_amount, format_chf, format_compact, format_percent, format_whole_percent};

const HEIGHT: f64 = 210.0;
/// Room for the label of the line above the curve.
const TOP: f64 = 26.0;
const BOTTOM: f64 = 26.0;
const SIDE: f64 = 6.0;
const POINTS: usize = 121;
/// The share of the runs left out on the right, where a few end very far out.
const LEFT_OUT: f64 = 0.02;
/// On the left so few that what the curve starts with is still there in 100 % of the runs.
const LEFT_OUT_BELOW: f64 = 0.004;
/// Room a label below the axis needs.
const LABEL_WIDTH: f64 = 58.0;
/// The height of a row of names of the cases above the curve, and about the width of a character.
const NAME_ROW: f64 = 16.0;
const NAME_CHARACTER: f64 = 7.0;

/// How close to the line of a case a tap means the case.
const NEAR: f64 = 10.0;

/// Where a case ends with the same return every year.
#[derive(Clone, PartialEq)]
struct CaseMark {
    name: &'static str,
    amount: f64,
}

/// Places names of these widths, centred at `places` from left to right: for each its middle and
/// its row, counted from the curve, so that none covers another or is cut off.
fn place_names(places: &[(f64, f64)], width: f64) -> Vec<(f64, usize)> {
    let mut ends: Vec<f64> = Vec::new();
    places
        .iter()
        .map(|(x, name)| {
            let middle = x.clamp(name / 2.0, (width - name / 2.0).max(name / 2.0));
            let row = ends.iter().position(|end| middle - name / 2.0 > *end).unwrap_or(ends.len());
            ends.resize(ends.len().max(row + 1), 0.0);
            ends[row] = middle + name / 2.0 + 4.0;
            (middle, row)
        })
        .collect()
}

/// One of the two curves, ready to be drawn.
#[derive(Clone, PartialEq)]
struct Bell {
    /// Sorted.
    amounts: Vec<f64>,
    curve: Vec<(f64, f64)>,
    scale: CentredScale,
    mark: f64,
    mark_label: String,
    /// From left to right.
    cases: Vec<CaseMark>,
    /// The areas from left to right: up to where, and their class.
    areas: Vec<(f64, &'static str)>,
    /// Swatch and text.
    legend: Vec<(&'static str, String)>,
    wealth: bool,
    /// How much of the need is nearly certain, in words.
    certain: Option<String>,
}

/// AHV and PK as the least there is per month, while working. In retirement the curve shows what
/// is taken from the wealth, without them.
fn pensions_of(likely: &Likelihood) -> Option<f64> {
    (likely.retirement_age.is_some() && likely.pensions_monthly >= 1.0).then_some(likely.pensions_monthly)
}

impl Bell {
    /// The curve over an axis that presses large amounts together, so that the median is near the
    /// centre: gains multiply, and crypto reaches very far to the right. It starts at `floor`, what there is in any case, or where the first
    /// runs end: further left there would be nothing to see. None if all runs end the same, as without anything that fluctuates.
    fn curve_of(
        amounts: &[f64],
        mark: f64,
        floor: Option<f64>,
        cases: &[CaseMark],
    ) -> Option<(Vec<(f64, f64)>, CentredScale)> {
        let last = amounts.len().checked_sub(1)?;
        let at = |share: f64| amounts[(last as f64 * share) as usize];
        let (low, middle, high) = (at(LEFT_OUT_BELOW), at(0.5), at(1.0 - LEFT_OUT));
        if high - low < middle * 0.01 || middle < 1.0 || mark < 1.0 {
            return None;
        }
        // At least a fiftieth of the middle: there is no zero on this axis.
        let marks = || cases.iter().map(|case| case.amount).chain([mark]);
        let from = floor.map_or(low, |floor| floor.min(low)).max(middle / 50.0);
        let from = marks().fold(from, |from, mark| from.min(mark / 1.1));
        let to = marks().fold(high, |to, mark| to.max(1.1 * mark));
        let scale = CentredScale::new(from, middle, to);
        let places: Vec<f64> = amounts.iter().map(|amount| scale.place(amount.max(from / 10.0))).collect();
        let curve = density(&places, 0.0, 1.0, POINTS);
        let curve: Vec<_> = curve.into_iter().map(|(place, height)| (scale.amount(place), height)).collect();
        (!curve.is_empty()).then_some((curve, scale))
    }

    /// Per month, with what the plan needs as the line: right of it the money lasts.
    fn per_month(amounts: Vec<f64>, need: f64, likely: &Likelihood, cases: Vec<CaseMark>) -> Option<Self> {
        let (curve, scale) = Self::curve_of(&amounts, need, pensions_of(likely), &cases)?;
        let (lasts, short) = (format_whole_percent(likely.lasts), format_whole_percent(1.0 - likely.lasts));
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
            curve,
            scale,
            amounts,
            cases,
            mark: need,
            mark_label: if likely.retirement_age.is_some() {
                trf!("Dein Bedarf: {}", "You need: {}", format_chf(need))
            } else {
                trf!("Deine Entnahme: {}", "You withdraw: {}", format_chf(need))
            },
            areas: vec![(need, "bell__area bell__area--short"), (f64::INFINITY, "bell__area bell__area--good")],
            legend: vec![
                ("short", trf!("reicht nicht: {short}", "does not last: {short}")),
                ("good", trf!("reicht: {lasts}", "lasts: {lasts}")),
            ],
            wealth: false,
        })
    }

    /// The wealth at retirement, with the middle as the line and 8 of 10 runs in colour.
    fn wealth(amounts: Vec<f64>, likely: &Likelihood, cases: Vec<CaseMark>) -> Option<Self> {
        let range = likely.at_retirement?;
        let (curve, scale) = Self::curve_of(&amounts, range.middle, None, &cases)?;
        let rough = |amount: f64| format_chf((amount / 1000.0).round() * 1000.0);
        let (low, high) = (rough(range.low), rough(range.high));
        Some(Self {
            certain: None,
            curve,
            scale,
            amounts,
            cases,
            mark: range.middle,
            mark_label: trf!("Median: {}", "Median: {}", rough(range.middle)),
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

    /// As exact as it is shown: for a case the same as on the overview.
    fn rounded(&self, amount: f64, is_case: bool) -> f64 {
        let digits = if self.wealth {
            1000.0
        } else if is_case {
            1.0
        } else {
            10.0
        };
        (amount / digits).round() * digits
    }

    fn tooltip(&self, amount: f64, case: Option<&CaseMark>) -> AnyView {
        let share = format_whole_percent(share_at_least(&self.amounts, amount));
        let rounded = format_chf(self.rounded(amount, case.is_some()));
        let title = if self.wealth {
            trf!("{rounded} oder mehr", "{rounded} or more")
        } else {
            trf!("{rounded} pro Monat oder mehr", "{rounded} per month or more")
        };
        view! {
            {case.map(|case| view! { <p class="chart__tooltip-title">{case.name}</p> })}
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
    let cases = (!bell.cases.is_empty()).then(|| {
        let columns = bell.cases.iter().map(|case| {
            let amount = bell.rounded(case.amount, true);
            view! {
                <li>
                    <span>{case.name}</span>
                    <span>{format_amount(amount)}</span>
                    <strong>{format_whole_percent(share_at_least(&bell.amounts, case.amount))}</strong>
                </li>
            }
        });
        let columns = columns.collect_view();
        view! {
            <p class="likely__text bell__text">{tr("Die Fälle der Übersicht, mit jedes Jahr gleicher Rendite: Betrag und in wie vielen Verläufen es mindestens so viel ist.", "The cases of the overview, with the same return every year: amount and in how many courses it is at least that much.")}</p>
            <ul class="bell__steps">{columns}</ul>
        }
    });
    let certain = bell.certain.clone().map(|text| view! { <p class="bell__certain">{text}</p> });
    let bell = StoredValue::new(bell);
    let (from, to) = bell.with_value(Bell::bounds);
    let width = move || width.get().max(200.0);
    let scale = bell.with_value(|bell| bell.scale);
    let x = move |amount: f64| SIDE + (width() - 2.0 * SIDE) * scale.place(amount);
    let amount_at = move |point: usize| scale.amount(point as f64 / (POINTS - 1) as f64);
    // A case if its line is near, as a finger does not hit it exactly.
    let pointed_at = move |point: usize| {
        let amount = amount_at(point);
        let away = |case: &CaseMark| (x(case.amount) - x(amount)).abs();
        let near = bell.with_value(|bell| {
            bell.cases.iter().filter(|case| away(case) <= NEAR).min_by(|a, b| away(a).total_cmp(&away(b))).cloned()
        });
        (near.as_ref().map_or(amount, |case| case.amount), near)
    };
    // The names of the cases stand in as many rows as they need, between the label and the curve.
    let names = Memo::new(move |_| {
        let places = bell.with_value(|bell| {
            bell.cases.iter().map(|c| (x(c.amount), c.name.chars().count() as f64 * NAME_CHARACTER)).collect::<Vec<_>>()
        });
        place_names(&places, width())
    });
    let extra = move || names.with(|names| names.iter().map(|(_, row)| row + 1).max().unwrap_or(0)) as f64 * NAME_ROW;
    let start_label = bell.with_value(|bell| {
        let digits = if bell.wealth { 1000.0 } else { 10.0 };
        bell.format_tick((from / digits).round() * digits)
    });

    let svg = move || {
        let (top, height) = (TOP + extra(), HEIGHT + extra());
        let floor = height - BOTTOM;
        bell.with_value(|bell| {
            let highest = bell.curve.iter().map(|(_, height)| *height).fold(0.0, f64::max);
            let y = |value: f64| floor - (floor - top) * value / highest;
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
                    let outline = std::iter::once(edge(left)).chain(inside).chain([edge(right)]).map(point);
                    let outline = outline.collect::<Vec<_>>().join("L");
                    view! { <path class=*class d=format!("M{:.2},{floor}L{outline}L{:.2},{floor}Z", x(left), x(right))></path> }
                })
                .collect_view();
            let line = bell.curve.iter().copied().map(point).collect::<Vec<_>>().join("L");
            // Round amounts as far as there is room, but none cut off at the edges.
            // The start has its own label.
            let mut free_from = SIDE + 1.5 * LABEL_WIDTH;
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
                    view! { <text class="chart__tick" x=x(tick) y=height - 8.0 text-anchor="middle">{bell.format_tick(tick)}</text> }
                })
                .collect_view();
            let mark = x(bell.mark);
            let (anchor, label_x) = match mark / width() {
                ..0.35 => ("start", mark - 1.0),
                0.65.. => ("end", mark + 1.0),
                _ => ("middle", mark),
            };
            let (case_lines, case_names) = names.with(|names| {
                let lines = bell.cases.iter().zip(names).map(|(case, (_, row))| {
                    let (at, from) = (x(case.amount), top - 2.0 - *row as f64 * NAME_ROW);
                    view! { <line class="bell__case" x1=at x2=at y1=from y2=floor></line> }
                });
                let labels = bell.cases.iter().zip(names).map(|(case, (middle, row))| {
                    let y = top - 6.0 - *row as f64 * NAME_ROW;
                    view! { <text class="bell__case-name" x=*middle y=y text-anchor="middle">{case.name}</text> }
                });
                (lines.collect_view(), labels.collect_view())
            });
            view! {
                <svg class="chart__svg" width=width() height=height viewBox=format!("0 0 {} {height}", width())
                    role="img" aria-label=label.clone()
                    on:mousemove=move |ev| {
                        let share = (f64::from(ev.offset_x()) - SIDE) / (width() - 2.0 * SIDE);
                        hover.set(Some((share.clamp(0.0, 1.0) * (POINTS - 1) as f64).round() as usize));
                    }
                    on:mouseleave=move |_| hover.set(None)>
                    {areas}
                    <path class="bell__line" d=format!("M{line}")></path>
                    <line class="chart__axis" x1=SIDE x2=width() - SIDE y1=floor y2=floor></line>
                    {move || hover.get().map(pointed_at).map(|(amount, _)| view! {
                        <line class="chart__cursor" x1=x(amount) x2=x(amount) y1=top y2=floor></line>
                    })}
                    {case_lines}
                    <line class="bell__mark" x1=mark x2=mark y1=TOP - 6.0 y2=floor></line>
                    {case_names}
                    <text class="bell__label" x=label_x y=TOP - 12.0 text-anchor=anchor>{bell.mark_label.clone()}</text>
                    <text class="chart__tick" x=SIDE y=height - 8.0 text-anchor="start">{start_label.clone()}</text>
                    {ticks}
                </svg>
            }
        })
    };
    let tip = move || {
        let (amount, case) = pointed_at(hover.get()?);
        let tooltip = bell.with_value(|bell| bell.tooltip(amount, case.as_ref()));
        Some(view! { <div class="chart__tooltip" style=tooltip_position(x(amount), width())>{tooltip}</div> })
    };
    view! {
        <div class="chart" node_ref=container>{svg} {tip}</div>
        <ul class="legend">{legend}</ul>
        {certain}
        {cases}
    }
}

/// What the first card under «Risiko» shows.
#[derive(Clone, Copy, PartialEq)]
pub enum RunsView {
    PerMonth,
    /// The wealth at retirement, only while working.
    Wealth,
    ByAge,
}

/// The runs as a curve or by age, with the choice between them.
#[component]
pub fn BellCurve(plan: FinancialPlan, likely: Likelihood, view: RwSignal<RunsView>) -> impl IntoView {
    let by_age = likely.by_age.clone();
    let Some(all) = all_runs(&plan, crate::browser::today()) else { return age_chart(by_age).into_any() };
    // In retirement what is taken from the wealth, as it is entered there.
    let pensions = if likely.retirement_age.is_none() { likely.pensions_monthly } else { 0.0 };
    let ends = steady_ends(&plan, crate::browser::today());
    let marks = |amount_of: &dyn Fn(&SteadyEnd) -> Option<f64>| -> Vec<CaseMark> {
        let mark = |end: &SteadyEnd| {
            let name = short_name(end.case);
            amount_of(end).filter(|amount| *amount >= 1.0).map(|amount| CaseMark { name, amount })
        };
        let mut marks: Vec<CaseMark> = ends.iter().filter_map(mark).collect();
        marks.sort_by(|a, b| a.amount.total_cmp(&b.amount));
        marks
    };
    let monthly_marks = marks(&|end| Some(end.monthly - pensions));
    let wealth_marks = marks(&|end| end.at_retirement);
    // Only where the two lines are visibly apart, which takes more than one asset that fluctuates.
    let base = ends.iter().find(|end| end.case == Scenario::Base).and_then(|end| end.at_retirement);
    let middle_is_higher = base.zip(likely.at_retirement).is_some_and(|(base, range)| range.middle > base * 1.02)
        && plan.assets.iter().filter(|asset| asset.risk().volatility() > 0.0).count() > 1;
    let monthly = all.monthly.iter().map(|amount| (amount - pensions).max(0.0)).collect();
    let per_month = Bell::per_month(monthly, (likely.need_monthly - pensions).max(0.0), &likely, monthly_marks);
    let wealth = all.at_retirement.and_then(|amounts| Bell::wealth(amounts, &likely, wealth_marks));
    let Some(per_month) = per_month else { return age_chart(by_age).into_any() };
    let bells = StoredValue::new((per_month, wealth));
    let has_wealth = bells.with_value(|(_, wealth)| wealth.is_some());
    let mut choices = vec![(RunsView::PerMonth, tr("Pro Monat", "Per month").to_owned())];
    if has_wealth {
        choices.push((RunsView::Wealth, tr("Vermögen", "Wealth").to_owned()));
    }
    choices.push((RunsView::ByAge, tr("Nach Alter", "By age").to_owned()));
    let (views, options): (Vec<_>, Vec<_>) = choices.into_iter().unzip();
    let views = StoredValue::new(views);
    // The plan may have retired since the choice.
    let active = move || views.with_value(|views| views.iter().position(|v| *v == view.get()).unwrap_or(0));
    let shown = Memo::new(move |_| views.with_value(|views| views[active()]));
    let switch = view! {
        <Switch label=tr("Was gezeigt wird", "What is shown") options wide=true active=Signal::derive(active)
            on_choose=move |i| view.set(views.with_value(|views| views[i])) />
    };
    let retired = likely.retirement_age.is_none();
    let rate = (!retired).then(|| {
        let rate = format_percent(plan.assumptions.withdrawal_rate);
        match saving_withdrawal_rate(&plan).map(format_percent) {
            Some(saving) => trf!(
                "{rate} des Vermögens pro Jahr, bei Sparen {saving}",
                "{rate} of the wealth per year, with saving {saving}"
            ),
            None => trf!("{rate} des Vermögens pro Jahr", "{rate} of the wealth per year"),
        }
    });
    let until_age = likely.until_age;
    let start = pensions_of(&likely).map(|pensions| {
        let pensions = format_chf((pensions / 10.0).round() * 10.0);
        trf!(
            " Links beginnt sie etwa bei AHV und PK ({pensions}): So viel hast du auch ohne Vermögen.",
            " On the left it starts at about AHV and PK ({pensions}): you have that much even without any wealth."
        )
    });
    let text = move || {
        if shown.get() == RunsView::Wealth {
            tr("So viel Vermögen hast du bei der Pensionierung, in heutiger Kaufkraft. Je höher die Kurve, desto mehr Verläufe enden dort. Median: Die Hälfte liegt darüber, die Hälfte darunter.", "This is how much wealth you have at retirement, in today's purchasing power. The higher the curve, the more courses end there. Median: half are above, half below.").to_owned()
        } else if retired {
            trf!(
                "So viel könntest du pro Monat entnehmen, damit es bis {until_age} reicht. Je höher die Kurve, desto mehr Verläufe enden dort.",
                "This much you could withdraw per month so that it lasts until {until_age}. The higher the curve, the more courses end there."
            )
        } else {
            let start = start.as_deref().unwrap_or_default();
            trf!(
                "Von so viel könntest du im Alter pro Monat leben, damit es bis {until_age} reicht, mit AHV und PK und in heutiger Kaufkraft. Je höher die Kurve, desto mehr Verläufe enden dort.{start}",
                "This much you could live on per month in retirement so that it lasts until {until_age}, with AHV and PK and in today's purchasing power. The higher the curve, the more courses end there.{start}"
            )
        }
    };
    let chart = move || {
        let bell = bells.with_value(|(per_month, wealth)| {
            if shown.get() == RunsView::Wealth { wealth.clone() } else { None }.unwrap_or_else(|| per_month.clone())
        });
        view! { <BellChart bell /> }
    };
    let compared = move || {
        if shown.get() == RunsView::Wealth && middle_is_higher {
            return Some(view! {
                <p class="muted likely__note">
                    {tr("Der Median liegt höher als Base: Pro Anlage sind beide gleich, aber dass alle zugleich schlecht laufen, ist selten, und ein gutes Ergebnis bringt mehr, als ein schlechtes kostet.", "The median is higher than base: for each investment they are the same, but all of them rarely do badly at once, and a good result brings more than a bad one costs.").to_owned()}
                </p>
            });
        }
        let rate = rate.clone().filter(|_| shown.get() == RunsView::PerMonth)?;
        Some(view! {
            <p class="muted likely__note">
                {trf!("Die vier Fälle rechnen wie die Übersicht: Du entnimmst {rate}. Die Kurve reicht viel weiter nach rechts, weil das Geld dort bis {until_age} ganz aufgebraucht wird und bis dann gleich angelegt bleibt wie heute.", "The four cases are calculated like the overview: you withdraw {rate}. The curve goes much further to the right, as there the money is used up completely by {until_age} and stays invested as it is today until then.")}
            </p>
        })
    };
    let content = move || {
        if shown.get() == RunsView::ByAge {
            return age_chart(by_age.clone()).into_any();
        }
        view! { <p class="likely__text bell__text">{text()}</p> {chart()} {compared()} }.into_any()
    };
    view! { <div class="bell">{switch} {content}</div> }.into_any()
}

#[cfg(test)]
mod tests {
    use super::place_names;

    #[test]
    fn names_move_up_where_they_would_cover_each_other() {
        // The first two are too close, the last one is at the edge.
        assert_eq!(
            place_names(&[(100.0, 60.0), (130.0, 30.0), (200.0, 30.0), (295.0, 30.0)], 300.0),
            [(100.0, 0), (130.0, 1), (200.0, 0), (285.0, 0)]
        );
        assert_eq!(place_names(&[(5.0, 60.0)], 300.0), [(30.0, 0)]);
    }
}
