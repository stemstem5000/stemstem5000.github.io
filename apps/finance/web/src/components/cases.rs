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

/// The case to look at, above all it holds for: under «Übersicht» and «Projektion» alike. Each
/// shows its result, unless there is nothing to compare; the chosen one is explained below.
/// `note` says what follows the choice on this page.
#[component]
pub fn CaseChoice(
    #[prop(into)] evaluated: Signal<(FinancialPlan, PlanEvaluation)>,
    active: RwSignal<usize>,
    note: &'static str,
) -> impl IntoView {
    let row = NodeRef::<Div>::new();
    slide_marker(move || row.get().map(Into::into), move || active.track());
    let outcomes = Memo::new(move |_| {
        evaluated.with(|(plan, evaluation)| {
            is_comparable(evaluation).then(|| Scenario::CASES.map(|s| run_scenario(plan, s, today())))
        })
    });
    // The withdrawal rate of saving only and until which age it lasts, if it is not the one of the plan.
    let saving_rate = Memo::new(move |_| {
        evaluated.with(|(plan, _)| {
            saving_withdrawal_rate(plan).map(|rate| (format_percent(rate), plan.assumptions.plan_until_age()))
        })
    });
    let result = move |i: usize| {
        outcomes.with(|outcomes| {
            outcomes.as_ref().map(|outcomes| {
                let class = if outcomes[i].is_enough() { "case__result" } else { "case__result case__result--short" };
                view! { <span class=class>{short_result(outcomes[i])}</span> }
            })
        })
    };
    let buttons = Scenario::CASES
        .into_iter()
        .enumerate()
        .map(|(i, scenario)| {
            view! {
                <button type="button" class="tab" class:tab--active=move || active.get() == i
                    aria-pressed=move || (active.get() == i).to_string() on:click=move |_| active.set(i)>
                    <span class="case__name">{short_name(scenario)}</span>
                    {move || result(i)}
                </button>
            }
        })
        .collect_view();
    let chosen = move || Scenario::CASES[active.get()];
    view! {
        <div class="cases">
            <div class="tabs tabs--case tabs--wide" role="group" aria-label=tr("Szenario", "Scenario") node_ref=row>{buttons}</div>
            <p class="muted cases__text" aria-live="polite">
                <strong>{move || name(chosen())}</strong> ": " {move || description(chosen())} ". "
                {move || saving_rate.get().filter(|_| chosen() == Scenario::SavingOnly).map(|(rate, age)| trf!("Entnahme {rate} pro Jahr, damit es bis {age} reicht. ", "Withdrawal {rate} per year, so that it lasts until {age}. "))}
                <Info about=tr("Szenarien", "Scenarios")>
                    {tr("Was, wenn deine Anlagen über all die Jahre schlechter oder besser laufen als erwartet? Und was, wenn du gar nicht anlegst? ", "What if your investments do worse or better than expected over all these years? And what if you do not invest at all? ")}
                    {note}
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
pub fn CaseStatus(
    #[prop(into)] evaluated: Signal<(FinancialPlan, PlanEvaluation)>,
    active: RwSignal<usize>,
) -> impl IntoView {
    let show_assumptions = RwSignal::new(false);
    // Without anything to compare there is no choice: then it is the plan as entered.
    let comparable = Memo::new(move |_| evaluated.with(|(_, evaluation)| is_comparable(evaluation)));
    let case = move || if comparable.get() { Scenario::CASES[active.get()] } else { Scenario::Base };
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
        {move || comparable.get().then(|| view! {
            <CaseChoice evaluated active note=tr("Die Vorsorge und das Vermögen darunter gelten für den gewählten Fall, in heutiger Kaufkraft. Das sind Beispiele, keine Vorhersagen.", "The retirement provision and the wealth below are for the chosen case, in today's purchasing power. These are examples, not predictions.") />
        })}
        <section class=frame aria-label=tr("Vorsorge", "Retirement")>
            {status}
            {move || comparable.get().then(|| evaluated.with(|(plan, _)| view! {
                <AssumptionsButton plan=plan.clone() shown=show_assumptions />
            }))}
        </section>
        {figures}
        <ChancesCard evaluated />
    }
}
