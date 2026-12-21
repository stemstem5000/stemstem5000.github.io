//! «Wenn es schlechter läuft»: the plan next to three worse courses.

use finanzapp_core::scenarios::{HIGHER_INFLATION, LOWER_RETURN};
use finanzapp_core::{Asset, FinancialPlan, Outcome, PlanEvaluation, Scenario, run_scenario};
use leptos::prelude::*;

use super::overview::StatusIcon;
use crate::browser::{format_chf, today};

fn name(scenario: Scenario) -> &'static str {
    match scenario {
        Scenario::Plan => "Dein Plan",
        Scenario::LowerReturn => "Tiefere Rendite",
        Scenario::HigherInflation => "Höhere Inflation",
        Scenario::Crash => "Börsencrash",
    }
}

/// «2» or «1.5», for a number of percentage points.
fn points(value: f64) -> String {
    format!("{}", (value * 1000.0).round() / 10.0)
}

fn description(scenario: Scenario, retired: bool) -> String {
    match scenario {
        Scenario::Plan => "wie eingegeben".to_owned(),
        Scenario::LowerReturn => format!("jedes Jahr {} Prozentpunkte weniger, mindestens 0%", points(LOWER_RETURN)),
        Scenario::HigherInflation => format!("jedes Jahr {} Prozentpunkte mehr", points(HIGHER_INFLATION)),
        Scenario::Crash if retired => "gleich im nächsten Jahr".to_owned(),
        Scenario::Crash => "im letzten Jahr vor der Pensionierung".to_owned(),
    }
}

/// The result in words and the amount per month that goes with it.
fn result(outcome: Outcome) -> (String, String) {
    match outcome {
        Outcome::Working { coverage, surplus_monthly } => (
            format!("{:.0}% gedeckt", (coverage * 100.0).floor()),
            if surplus_monthly >= 0.0 {
                format!("{} pro Monat Reserve", format_chf(surplus_monthly))
            } else {
                format!("{} pro Monat fehlen", format_chf(-surplus_monthly))
            },
        ),
        Outcome::Retired { runs_out_age, until_age, max_monthly } => (
            match runs_out_age {
                Some(age) => format!("geht mit {age} aus"),
                None => format!("reicht bis Alter {until_age}"),
            },
            format!("höchstens {} pro Monat", format_chf(max_monthly)),
        ),
    }
}

/// What the crash does to each asset, so an estimate that is wrong stands out.
fn crash_losses(assets: &[Asset]) -> String {
    assets
        .iter()
        .map(|asset| {
            let loss = match asset.risk().crash_loss() {
                0.0 => "kein Verlust".to_owned(),
                loss => format!("−{:.0}%", loss * 100.0),
            };
            let estimated = if asset.risk.is_none() { " (geschätzt)" } else { "" };
            format!("{} {loss}{estimated}", asset.name)
        })
        .collect::<Vec<_>>()
        .join(" · ")
}

/// Nothing without a need or without money to live off: then there is nothing to compare.
#[component]
pub fn ScenariosCard(#[prop(into)] evaluated: Signal<(FinancialPlan, PlanEvaluation)>) -> impl IntoView {
    move || {
        evaluated.with(|(plan, evaluation)| {
            let comparable = match &evaluation.drawdown {
                Some(d) => d.need_monthly > 0.0 && d.available > 0.0,
                None => evaluation.summary.pension.required_monthly > 0.0 && !plan.assets.is_empty(),
            };
            if !comparable {
                return None;
            }
            let retired = evaluation.drawdown.is_some();
            let rows = Scenario::ALL
                .into_iter()
                .map(|scenario| {
                    let outcome = run_scenario(plan, scenario, today());
                    let (text, amount) = result(outcome);
                    view! {
                        <li class="scenario">
                            <StatusIcon passed=outcome.is_enough() />
                            <span class="scenario__name">
                                <strong>{name(scenario)}</strong>
                                <span class="cell-detail">{description(scenario, retired)}</span>
                            </span>
                            <span class="scenario__result">
                                <strong>{text}</strong>
                                <span class="cell-detail">{amount}</span>
                            </span>
                        </li>
                    }
                })
                .collect_view();
            Some(view! {
                <section class="card">
                    <h2>"Wenn es schlechter läuft"</h2>
                    <p class="muted">
                        "Dein Plan, wenn sich jeweils eine Annahme verschlechtert. Beträge in heutiger Kaufkraft."
                    </p>
                    <ul class="scenarios">{rows}</ul>
                    <p class="muted scenarios__note">
                        "Im Crash: " {crash_losses(&plan.assets)}
                        {if retired {
                            ". Danach gilt wieder deine Rendite, ohne dass der Verlust aufgeholt wird."
                        } else {
                            ". Bis zur Pensionierung bleibt keine Zeit, den Verlust aufzuholen."
                        }}
                        " Wie stark eine Anlage schwankt, wählst du unter «Eingaben». "
                        "Das sind Beispiele, keine Vorhersagen."
                    </p>
                </section>
            })
        })
    }
}
