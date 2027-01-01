//! The top of the overview: how the plan ends, with the choice between saving only, bear, base and
//! bull case. All figures below it follow the chosen case.

use finanzapp_core::{
    Course, Drawdown, FinancialPlan, GapCoverage, Outcome, PlanEvaluation, PlanSummary, Scenario, Trend, case_summary,
    gap_coverage, run_scenario, saving_withdrawal_rate, scenario_course,
};
use leptos::html::Div;
use leptos::prelude::*;
use spaces_core::lang::tr;
use spaces_core::trf;
use spaces_web::tabs::slide_marker;

use super::info::Info;
use super::likelihood::ChancesCard;
use super::overview::{KpiTiles, pension_class, pension_status};
use super::retirement::{DrawdownKpis, drawdown_class, drawdown_status};
use super::scenarios::{AssumptionsButton, description, is_comparable, name, short_name};
use super::wealth_chart::BASE;
use crate::browser::{format_percent, today};

/// The result of a case in as few characters as fit in a quarter of a phone's width.
fn short_result(outcome: Outcome) -> String {
    match outcome {
        Outcome::Working { coverage, .. } => format!("{:.0}%", (coverage * 100.0).floor()),
        Outcome::Retired { trend: Trend::Grows, .. } => tr("wächst", "grows").to_owned(),
        Outcome::Retired { trend: Trend::Stays, .. } => tr("bleibt", "stays").to_owned(),
        Outcome::Retired { lasts_until_age: Some(age), .. } => trf!("bis {age}", "to {age}"),
        Outcome::Retired { .. } => tr("reicht", "lasts").to_owned(),
    }
}

/// The four cases with their results; the chosen one is explained below. `saving_rate` is the
/// withdrawal rate of saving only and until which age it lasts, if it is not the one of the plan.
#[component]
fn CaseChoice(
    outcomes: [Outcome; 4],
    active: RwSignal<usize>,
    #[prop(into)] saving_rate: Signal<Option<(String, i32)>>,
) -> impl IntoView {
    let row = NodeRef::<Div>::new();
    slide_marker(move || row.get().map(Into::into), move || active.track());
    let buttons = Scenario::CASES
        .into_iter()
        .zip(outcomes)
        .enumerate()
        .map(|(i, (scenario, outcome))| {
            let result = if outcome.is_enough() { "case__result" } else { "case__result case__result--short" };
            view! {
                <button type="button" class="tab" class:tab--active=move || active.get() == i
                    aria-pressed=move || (active.get() == i).to_string() on:click=move |_| active.set(i)>
                    <span class="case__name">{short_name(scenario)}</span>
                    <span class=result>{short_result(outcome)}</span>
                </button>
            }
        })
        .collect_view();
    let chosen = move || Scenario::CASES[active.get()];
    view! {
        <div class="cases">
            <div class="tabs tabs--case tabs--wide" role="group" aria-label=tr("Szenario", "Scenario") node_ref=row>{buttons}</div>
            <p class="muted cases__text">
                <strong>{move || name(chosen())}</strong> ": " {move || description(chosen())} ". "
                {move || saving_rate.get().filter(|_| chosen() == Scenario::SavingOnly).map(|(rate, age)| trf!("Entnahme {rate} pro Jahr, damit es bis {age} reicht. ", "Withdrawal {rate} per year, so that it lasts until {age}. "))}
                <Info about=tr("Szenarien", "Scenarios")>
                    {tr("Was, wenn deine Anlagen über all die Jahre schlechter oder besser laufen als erwartet? Und was, wenn du gar nicht anlegst? ", "What if your investments do worse or better than expected over all these years? And what if you do not invest at all? ")}
                    {tr("Alle Zahlen dieser Karte und das Vermögen darunter gelten für den gewählten Fall, in heutiger Kaufkraft. Das sind Beispiele, keine Vorhersagen.", "All figures of this card and the wealth below are for the chosen case, in today's purchasing power. These are examples, not predictions.")}
                </Info>
            </p>
        </div>
    }
}

/// The figures of one case.
#[derive(Clone, PartialEq)]
enum Shown {
    Working { summary: PlanSummary, retirement_year: i32, target_rate: f64, gap: Option<GapCoverage> },
    Retired { drawdown: Drawdown, wealth: f64 },
}

impl Shown {
    fn of(plan: &FinancialPlan, evaluation: &PlanEvaluation, case: Scenario) -> Self {
        let is_base = case == Scenario::Base;
        if let Some(entered) = &evaluation.drawdown {
            let drawdown = match scenario_course(plan, case, today()) {
                Course::Retired(drawdown) if !is_base => drawdown,
                _ => entered.clone(),
            };
            return Self::Retired { drawdown, wealth: evaluation.summary.wealth.current };
        }
        let summary = if is_base { evaluation.summary.clone() } else { case_summary(plan, case, today()) };
        Self::Working {
            gap: gap_coverage(plan, &summary.pension),
            summary,
            retirement_year: plan.assumptions.retirement_year(),
            target_rate: plan.assumptions.target_replacement_rate,
        }
    }
}

/// How the plan ends in the chosen case, and the key figures that go with it.
#[component]
pub fn CaseStatus(#[prop(into)] evaluated: Signal<(FinancialPlan, PlanEvaluation)>) -> impl IntoView {
    let active = RwSignal::new(BASE);
    let show_assumptions = RwSignal::new(false);
    // None without anything to compare: then it is the plan as entered.
    let outcomes = Memo::new(move |_| {
        evaluated.with(|(plan, evaluation)| {
            is_comparable(evaluation).then(|| Scenario::CASES.map(|s| run_scenario(plan, s, today())))
        })
    });
    let saving_rate = Memo::new(move |_| {
        evaluated.with(|(plan, _)| {
            saving_withdrawal_rate(plan).map(|rate| (format_percent(rate), plan.assumptions.plan_until_age()))
        })
    });
    let case = move || if outcomes.with(Option::is_some) { Scenario::CASES[active.get()] } else { Scenario::Base };
    let shown = Memo::new(move |_| evaluated.with(|(plan, evaluation)| Shown::of(plan, evaluation, case())));
    let frame = move || {
        shown.with(|shown| match shown {
            Shown::Working { summary, .. } => pension_class(summary),
            Shown::Retired { drawdown, .. } => drawdown_class(drawdown),
        })
    };
    let status = move || match shown.get() {
        Shown::Working { summary, retirement_year, target_rate, gap } => {
            pension_status(summary, retirement_year, target_rate, gap)
        }
        Shown::Retired { drawdown, wealth } => drawdown_status(drawdown, wealth),
    };
    let figures = move || match shown.get() {
        Shown::Working { summary, retirement_year, .. } => {
            view! { <KpiTiles summary retirement_year case=name(case()) /> }.into_any()
        }
        Shown::Retired { drawdown, wealth } => view! { <DrawdownKpis drawdown wealth /> }.into_any(),
    };
    view! {
        <section class=frame aria-label=tr("Vorsorge", "Retirement")>
            {move || outcomes.get().map(|outcomes| view! { <CaseChoice outcomes active saving_rate /> })}
            {status}
            {move || outcomes.with(Option::is_some).then(|| evaluated.with(|(plan, _)| view! {
                <AssumptionsButton plan=plan.clone() shown=show_assumptions />
            }))}
        </section>
        <ChancesCard evaluated />
        {figures}
    }
}
