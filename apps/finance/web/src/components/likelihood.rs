//! «Wie sicher reicht dein Geld?»: the plan run through many good and bad courses of the
//! markets, at the top of «Risiko».

use finanzapp_core::chart::monotone_path;
use finanzapp_core::levers::BOND_RETURN;
use finanzapp_core::likelihood::{CAREFUL, TIGHT};
use finanzapp_core::{
    FinancialPlan, IncomeChance, IncomeLevel, Lever, Leverage, Levers, Likelihood, PlanEvaluation, RUNS, Risk, Safety,
    all_runs, broad_fund_return, gap_coverage, income_chances, levers, likelihood,
};
use leptos::prelude::*;
use spaces_core::lang::tr;
use spaces_core::trf;

use super::bell::{BellCurve, RunsView};
use super::info::Info;
use super::yearly_charts::{Scale, YearFrame};
use crate::browser::{format_amount, format_chf, format_percent, format_whole_percent, today};

type Evaluated = (FinancialPlan, PlanEvaluation);

/// The likelihood of the plan, calculated anew only when the plan changes.
fn likelihood_of(evaluated: Signal<Evaluated>) -> Memo<Option<Likelihood>> {
    Memo::new(move |_| evaluated.with(|(plan, _)| likelihood(plan, today())))
}

fn label(safety: Safety) -> &'static str {
    match safety {
        Safety::Safe => tr("Gut abgesichert", "Well covered"),
        Safety::Tight => tr("Knapp", "Tight"),
        Safety::Uncertain => tr("Unsicher", "Uncertain"),
    }
}

fn class(safety: Safety) -> &'static str {
    match safety {
        Safety::Safe => "safety safety--safe",
        Safety::Tight => "safety safety--tight",
        Safety::Uncertain => "safety safety--uncertain",
    }
}

fn sign(safety: Safety) -> &'static str {
    if safety == Safety::Safe { "✓" } else { "!" }
}

/// The rating; a tap on it explains all three.
fn badge(likely: &Likelihood) -> impl IntoView + use<> {
    let (current, age) = (likely.safety(), likely.until_age);
    let (safe, tight) = (format_whole_percent(CAREFUL), format_whole_percent(TIGHT));
    let meaning = |safety: Safety| match safety {
        Safety::Safe => trf!(
            "In mindestens {safe} der Börsenverläufe, also auch in den meisten schlechten.",
            "In at least {safe} of the courses of the markets, so also in most bad ones."
        ),
        Safety::Tight => trf!(
            "In {tight} bis {safe}. Nach schlechten Jahren müsstest du etwas anpassen.",
            "In {tight} to {safe}. After bad years you would have to adjust something."
        ),
        Safety::Uncertain => trf!(
            "In weniger als {tight}. Es braucht gute Börsenjahre.",
            "In less than {tight}. It takes good years in the markets."
        ),
    };
    let levels = [Safety::Safe, Safety::Tight, Safety::Uncertain]
        .map(|safety| {
            view! {
                <span class="safety-level">
                    <span class=class(safety)><span aria-hidden="true">{sign(safety)}</span> {label(safety)}</span>
                    {(safety == current).then(|| view! { <strong>{tr("Dein Plan", "Your plan")}</strong> })}
                    <span class="safety-level__text">{meaning(safety)}</span>
                </span>
            }
        })
        .collect_view();
    let shown = view! { <span aria-hidden="true">{sign(current)}</span> {label(current)} }.into_any();
    view! {
        <Info about=label(current) instead=(format!("{} safety--button", class(current)), shown)>
            {trf!("So oft reicht dein Geld bis {age}:", "How often your money lasts until {age}:")}
            {levels}
            {tr("100% braucht es nicht, dafür müsstest du auf viel verzichten. Die Grenzen hat die App gewählt.", "You do not need 100%, for that you would have to go without a lot. The limits are chosen by the app.")}
        </Info>
    }
}

/// «In etwa 8 von 10 Börsenverläufen reicht dein Geld bis 95.»
fn sentence(likely: &Likelihood) -> String {
    let age = likely.until_age;
    match likely.of_ten() {
        0 => trf!(
            "In fast keinem Börsenverlauf reicht dein Geld bis {age}.",
            "In almost no course of the markets does your money last until {age}."
        ),
        10 => trf!(
            "In fast allen Börsenverläufen reicht dein Geld bis {age}.",
            "In almost all courses of the markets your money lasts until {age}."
        ),
        n => trf!(
            "In etwa {n} von 10 Börsenverläufen reicht dein Geld bis {age}.",
            "In about {n} of 10 courses of the markets your money lasts until {age}."
        ),
    }
}

pub fn age_chart(by_age: Vec<(i32, f64)>) -> impl IntoView {
    let ages = by_age.iter().map(|(age, _)| *age).collect();
    let values = StoredValue::new(by_age);
    let draw = move |scale: Scale| {
        let points: Vec<(f64, f64)> =
            values.with_value(|v| v.iter().enumerate().map(|(i, (_, share))| (scale.x(i), scale.y(*share))).collect());
        let line = monotone_path(&points, true);
        let (first, last) = (points[0].0, points[points.len() - 1].0);
        let area = format!("{line}L{last:.2},{0:.2}L{first:.2},{0:.2}Z", scale.y(0.0));
        view! {
            <path class="chart__goal-area" d=area></path>
            <path class="chart__goal-line" d=line></path>
        }
        .into_any()
    };
    let tooltip = move |index: usize| {
        let (age, share) = values.with_value(|v| v[index]);
        view! {
            <p class="chart__tooltip-title">{trf!("Mit {age}", "At {age}")}</p>
            <p>{trf!("reicht es in {} der Verläufe", "it lasts in {} of the courses", format_whole_percent(share))}</p>
        }
        .into_any()
    };
    view! {
        <p class="likely__text bell__text">{tr("Anteil der Verläufe, in denen das Geld in diesem Alter noch reicht.", "Share of the courses in which the money still lasts at this age.")}</p>
        <YearFrame label=tr("Anteil der Verläufe, in denen das Geld reicht, nach Alter", "Share of the courses in which the money lasts, by age")
            years=ages ticks=vec![0.0, 0.25, 0.5, 0.75, 1.0] format_tick=format_whole_percent slots=false draw tooltip />
    }
}

/// In retirement: what is taken from the wealth, as it is entered there, and what would be careful.
fn amounts(likely: &Likelihood) -> impl IntoView + use<> {
    let amount = |monthly: f64| (monthly - likely.pensions_monthly).max(0.0);
    let (need, careful) = (amount(likely.need_monthly), (amount(likely.careful_monthly) / 10.0).floor() * 10.0);
    let per_month = tr(" pro Monat", " per month");
    view! {
        <ul class="likely__amounts">
            <li><span>{tr("Du entnimmst", "You withdraw")}</span> <span>{format_chf(need)} {per_month}</span></li>
            <li><span>{tr("Vorsichtig wären", "Careful would be")}</span> <strong>{format_chf(careful)} {per_month}</strong></li>
        </ul>
        <p class="muted likely__note">
            {tr("Aus dem Vermögen, zusätzlich zu AHV und PK. Der vorsichtige Betrag reicht in 85% der Verläufe.", "From your wealth, on top of AHV and PK. The careful amount lasts in 85% of the courses.")}
        </p>
    }
}

fn lever_text(lever: Lever) -> String {
    match lever {
        Lever::SaveMore { monthly } => {
            trf!("{} pro Monat mehr sparen", "Save {} more per month", format_chf(monthly))
        }
        Lever::ContributionsToFund => {
            tr("Gleich viel sparen, aber alles in einen breiten Fonds", "Save the same, but all into a broad fund")
                .into()
        }
        Lever::AccountsToFund => {
            tr("Geld auf Konten in einen breiten Fonds", "Move money in accounts to a broad fund").into()
        }
        Lever::SpeculationToFund => {
            tr("Krypto und einzelne Aktien in einen breiten Fonds", "Move crypto and single stocks to a broad fund")
                .into()
        }
        Lever::HalfToBonds { years } => trf!(
            "In den letzten {years} Jahren vor der Pensionierung die Hälfte in Anleihen",
            "Move half into bonds in the last {years} years before retirement"
        ),
        Lever::WorkLonger { years, until_age } => {
            trf!("{years} Jahre länger arbeiten, bis {until_age}", "Work {years} years longer, until {until_age}")
        }
        Lever::LiveOnLess { monthly, instead_of } => trf!(
            "Im Alter von {} statt {} pro Monat leben",
            "In retirement, live on {} instead of {} per month",
            format_chf(monthly),
            format_chf(instead_of)
        ),
    }
}

/// While working: what makes the plan safer, and by how much.
fn levers_list(plan: &FinancialPlan) -> Option<impl IntoView + use<>> {
    let Levers { today: lasts_today, helpful } = levers(plan, today())?;
    let title = tr("Was es sicherer macht", "What makes it safer");
    if helpful.is_empty() {
        return Some(
            view! {
                <h2>{title}</h2>
                <p class="likely__text">{tr("Dein Geld reicht in mindestens 85% der Verläufe. Dafür musst du nichts ändern.", "Your money lasts in at least 85% of the courses. You need not change anything for that.")}</p>
            }
            .into_any(),
        );
    }
    let rows = helpful
        .into_iter()
        .map(|Leverage { lever, lasts }| {
            view! { <li><span>{lever_text(lever)}</span> <strong>{format_whole_percent(lasts)}</strong></li> }
        })
        .collect_view();
    // Not safe yet, so it must not look like the 85% it is rounded to.
    let lasts_today = format_whole_percent(lasts_today.min(0.84));
    let fund_return = format_percent(broad_fund_return(plan));
    let bond_return = format_percent(BOND_RETURN);
    Some(
        view! {
            <h2>
                {title}
                <Info about=title>
                    {tr("Jede Zeile rechnet deinen Plan mit nur dieser einen Änderung neu durch. Gezeigt wird, was spürbar hilft. ", "Each line runs through your plan again with only this one change. Shown is what helps noticeably. ")}
                    {tr("Der Sparbetrag ist der kleinste, mit dem es in 85% der Verläufe reicht, höchstens aber 30% vom Lohn. Er ist meist höher als auf der ", "The amount to save is the smallest one with which it lasts in 85% of the courses, but at most 30% of your salary. It is mostly higher than on the ")}
                    {tr("Übersicht, weil er auch schlechte Börsenjahre auffängt. ", "overview, as it also makes up for bad years in the markets. ")}
                    {trf!("Ein breiter Fonds bringt hier {fund_return} pro Jahr und schwankt wie Aktien, Anleihen bringen {bond_return}. ", "A broad fund brings {fund_return} per year here and goes up and down like stocks, bonds bring {bond_return}. ")}
                    {tr("Der Notgroschen bleibt, wo er ist, und die Säule 3a bleibt Säule 3a. ", "The emergency fund stays where it is, and the Säule 3a stays Säule 3a. ")}
                    {tr("Das sind Wirkungen in der Modellrechnung, keine Anlageempfehlung.", "These are effects in the model calculation, not investment advice.")}
                </Info>
            </h2>
            <p class="likely__text">{tr("So oft reicht dein Geld, wenn du nur das änderst:", "How often your money lasts if you change only this:")}</p>
            <ul class="likely__amounts likely__levers">
                <li><span>{tr("Wie heute", "As it is today")}</span> <span>{lasts_today}</span></li>
                {rows}
            </ul>
        }
        .into_any(),
    )
}

fn explanation(with_curve: bool) -> impl IntoView {
    let percent = |risk: Risk| format_whole_percent(risk.volatility());
    let runs = format_amount(RUNS as f64);
    view! {
        <Info about=tr("Wie sicher reicht dein Geld?", "How safe is your money?")>
            {trf!("Die App spielt {runs} mögliche Börsenverläufe durch, mit guten und schlechten Jahren in zufälliger Reihenfolge. Das ist ", "The app runs through {runs} possible courses of the markets, with good and bad years in random order. This is ")}
            {tr("strenger als «gedeckt» auf der Übersicht, wo jedes Jahr dieselbe Rendite kommt: Verluste kurz nach der Pensionierung schaden mehr, als der ", "stricter than “covered” on the overview, where every year brings the same return: losses soon after retirement hurt more than the ")}
            {tr("Durchschnitt zeigt. Auch verliert die PK-Rente hier jedes Jahr etwas Kaufkraft, weil sie meist nicht angepasst wird. ", "average shows. Also, the PK pension loses some purchasing power every year here, as it is mostly not adjusted. ")}
            {trf!(
                "Angenommene Schwankung pro Jahr: Konto keine, gemischt {}, Aktien {}, einzelne Aktien {}, Krypto {}. ",
                "Assumed ups and downs per year: account none, mixed {}, stocks {}, single stocks {}, crypto {}. ",
                percent(Risk::Mixed), percent(Risk::Stocks), percent(Risk::SingleStocks), percent(Risk::Crypto)
            )}
            {tr("Deine erwartete Rendite ist bei jeder Anlage der Median, auch bei Krypto und einzelnen Aktien: Die Hälfte der Verläufe läuft besser, die Hälfte schlechter. Das Ergebnis ist also nur so gut wie diese Prognose. ", "Your expected return is the median for every investment, also for crypto and single stocks: half of the courses do better, half worse. So the result is only as good as this forecast. ")}
            {tr("In einem schlechten Jahr fallen Fonds und Aktien zusammen, Krypto hängt nur teilweise mit ihnen zusammen. ", "In a bad year funds and stocks fall together, crypto follows them only in part. ")}
            {with_curve.then(|| tr("Zur Skala der Kurve: Grosse Beträge sind zusammengedrückt, damit der Median etwa in der Mitte liegt. Rechts liegen die Beträge also viel weiter auseinander als links. ", "About the scale of the curve: large amounts are pressed together so that the median is about in the centre. So the amounts are much further apart on the right than on the left. "))}
            {tr("Der Notgroschen bleibt unangetastet. Das ist eine Modellrechnung, keine Vorhersage.", "The emergency fund stays untouched. This is a model calculation, not a prediction.")}
        </Info>
    }
}

/// On the overview: the same runs in three lines, from what is nearly certain to what the plan
/// reaches.
#[component]
pub fn ChancesCard(#[prop(into)] evaluated: Signal<Evaluated>) -> impl IntoView {
    let content = Memo::new(move |_| {
        evaluated.with(|(plan, evaluation)| {
            let likely = likelihood(plan, today())?;
            let gap = gap_coverage(plan, &evaluation.summary.pension);
            let chances = income_chances(&likely, &all_runs(plan, today())?, gap.as_ref());
            Some((likely, chances))
        })
    });
    move || {
        let (likely, chances) = content.get()?;
        let need = likely.need_monthly;
        let rows = chances
            .into_iter()
            .map(|chance| {
                let IncomeChance { level, amount, lasts } = chance;
                // Rounded down, so that it is never less than this share of the runs.
                let amount = if level == IncomeLevel::NearlyCertain { (amount / 10.0).floor() * 10.0 } else { amount };
                let share = format_whole_percent((amount / need * 100.0).floor() / 100.0);
                let meaning = match level {
                    IncomeLevel::NearlyCertain => {
                        trf!("fast sicher: {share} deines Bedarfs", "nearly certain: {share} of what you need")
                    }
                    IncomeLevel::Need => tr("dein ganzer Bedarf", "all you need").to_owned(),
                    IncomeLevel::GapTimes(times) if times < 1.0 => trf!(
                        "dein Vermögen deckt {} der Lücke",
                        "your wealth covers {} of the gap",
                        format_whole_percent(times)
                    ),
                    IncomeLevel::GapTimes(times) => {
                        trf!("dein Vermögen deckt die Lücke {times}-mal", "your wealth covers the gap {times} times")
                    }
                };
                view! {
                    <li class="chance" class:chance--need=level == IncomeLevel::Need>
                        <strong class="chance__share">{format_whole_percent(lasts)}</strong>
                        <span class="chance__text">
                            <span>{trf!("mindestens {} pro Monat", "at least {} per month", format_chf(amount))}</span>
                            <span class="cell-detail">{meaning}</span>
                        </span>
                        <span class="chance__bar" aria-hidden="true"><span style:width=format!("{:.1}%", lasts * 100.0)></span></span>
                    </li>
                }
            })
            .collect_view();
        let until_age = likely.until_age;
        Some(view! {
            <section class="card">
                <div class="card__head">
                    <h2>{tr("Wie sicher ist das?", "How certain is that?")} {explanation(false)}</h2>
                    {badge(&likely)}
                </div>
                <p class="muted">
                    {trf!("In so vielen Börsenverläufen mit guten und schlechten Jahren hast du bis {until_age} so viel zum Leben, Renten eingerechnet. Das gilt unabhängig vom Fall oben.", "In this many courses of the markets, with good and bad years, you have this much to live on until {until_age}, pensions included. It does not depend on the case above.")}
                </p>
                <ul class="chances">{rows}</ul>
            </section>
        })
    }
}

/// Under «Risiko» while working: what makes the plan safer.
#[component]
pub fn SaferCard(#[prop(into)] evaluated: Signal<Evaluated>) -> impl IntoView {
    move || evaluated.with(|(plan, _)| levers_list(plan)).map(|list| view! { <section class="card">{list}</section> })
}

/// The first card under «Risiko».
#[component]
pub fn LikelihoodCard(#[prop(into)] evaluated: Signal<Evaluated>) -> impl IntoView {
    let likely = likelihood_of(evaluated);
    // Out here, so the choice stays when the figures change.
    let view = RwSignal::new(RunsView::PerMonth);
    move || {
        let Some(likely) = likely.get() else {
            return view! {
                <p class="banner">
                    {tr("Hier siehst du, wie sicher dein Geld reicht. Dafür braucht es unter «Plan» deinen Lohn oder deine Entnahme und mindestens eine Anlage mit Betrag.", "Here you see how safely your money lasts. For that, enter your salary or your withdrawal and at least one investment with an amount under “Plan”.")}
                </p>
            }
            .into_any();
        };
        let rating = badge(&likely);
        view! {
            <section class="card">
                <div class="card__head">
                    <h2>{tr("Wie sicher reicht dein Geld?", "How safe is your money?")} {explanation(true)}</h2>
                    {rating}
                </div>
                <p class="likely__sentence">{sentence(&likely)}</p>
                {evaluated.with(|(plan, _)| view! { <BellCurve plan=plan.clone() likely=likely.clone() view /> })}
                {likely.age_assumed.then(|| view! {
                    <p class="muted likely__note">{tr("Ohne Geburtsjahr rechnet die App damit, dass du mit 65 aufhörst. Du trägst es unter «Plan» ein.", "Without your year of birth the app assumes that you stop at 65. You enter it under “Plan”.")}</p>
                })}
                {likely.at_retirement.is_none().then(|| amounts(&likely))}
            </section>
        }
        .into_any()
    }
}
