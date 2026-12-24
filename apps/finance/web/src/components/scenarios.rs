//! «Szenarien»: the plan as bear, base and bull case and without investing, stress tests and extreme events.

use finanzapp_core::scenarios::HIGHER_INFLATION;
use finanzapp_core::{Asset, FinancialPlan, Outcome, PlanEvaluation, Risk, Scenario, run_scenario};
use leptos::prelude::*;

use super::info::{Info, More};
use super::overview::StatusIcon;
use crate::browser::{format_chf, format_percent, today};

pub fn name(scenario: Scenario) -> &'static str {
    match scenario {
        Scenario::SavingOnly => "Nur sparen",
        Scenario::Bear => "Bear Case",
        Scenario::Base => "Base Case",
        Scenario::Bull => "Bull Case",
        Scenario::HigherInflation => "Höhere Inflation",
        Scenario::Crash => "Börsencrash",
        Scenario::CenturyCrash => "Jahrhundertcrash",
        Scenario::CryptoWorthless => "Krypto wird wertlos",
    }
}

fn format_loss(loss: f64) -> String {
    format!("{:.0}%", loss * 100.0)
}

pub fn description(scenario: Scenario) -> String {
    match scenario {
        Scenario::SavingOnly => "alles auf dem Konto, nichts angelegt".to_owned(),
        Scenario::Bear => "es läuft schlechter: tiefere Renditen".to_owned(),
        Scenario::Base => "dein Plan, wie eingegeben".to_owned(),
        Scenario::Bull => "es läuft besser: höhere Renditen".to_owned(),
        Scenario::HigherInflation => {
            format!("jedes Jahr {} Prozentpunkte mehr", (HIGHER_INFLATION * 1000.0).round() / 10.0)
        }
        Scenario::Crash => format!("Aktien verlieren {}", format_loss(Risk::Stocks.crash_loss())),
        Scenario::CenturyCrash => {
            format!("Aktien verlieren {}, wie ab 1929", format_loss(Risk::Stocks.century_crash_loss()))
        }
        Scenario::CryptoWorthless => "Krypto fällt auf null, der Rest läuft normal".to_owned(),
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

/// What the scenarios assume for each asset, so an estimate that is wrong stands out.
fn assumptions_table(assets: &[Asset]) -> impl IntoView + use<> {
    let rows = assets
        .iter()
        .map(|asset| {
            let losses = [asset.risk().crash_loss(), asset.risk().century_crash_loss()].map(|loss| match loss {
                0.0 => "–".to_owned(),
                loss => format!("−{}", format_loss(loss)),
            });
            view! {
                <tr>
                    <td>
                        {asset.name.clone()}
                        <span class="cell-detail">
                            {asset.chosen_risk().is_none().then_some("geschätzt: ")} {asset.risk().label()}
                        </span>
                    </td>
                    {Scenario::CASES
                        .map(|s| view! { <td class="num">{format_percent(s.expected_return(asset))}</td> })
                        .collect_view()}
                    {losses.map(|loss| view! { <td class="num">{loss}</td> }).collect_view()}
                </tr>
            }
        })
        .collect_view();
    view! {
        <div class="table-scroll">
            <table class="table scenario-table">
                <thead>
                    <tr>
                        <th>"Rendite p.a."</th>
                        {Scenario::CASES.map(|s| view! { <th class="num">{name(s).trim_end_matches(" Case")}</th> }).collect_view()}
                        <th class="num">"Crash"</th>
                        <th class="num">"Jh.-Crash"</th>
                    </tr>
                </thead>
                <tbody>{rows}</tbody>
            </table>
        </div>
    }
}

/// Nothing without a need or without money to live off: then there is nothing to compare.
#[component]
pub fn ScenariosCard(#[prop(into)] evaluated: Signal<(FinancialPlan, PlanEvaluation)>) -> impl IntoView {
    // Outside the content, so what is unfolded stays so when the figures change.
    let assumptions_open = RwSignal::new(false);
    move || {
        evaluated.with(|(plan, evaluation)| {
            let comparable = match &evaluation.drawdown {
                Some(d) => d.need_monthly > 0.0 && d.available > 0.0,
                None => evaluation.summary.pension.required_monthly > 0.0 && evaluation.summary.wealth.at_retirement_nominal > 0.0,
            };
            if !comparable {
                return None;
            }
            let retired = evaluation.drawdown.is_some();
            let list = |scenarios: &[Scenario]| {
                let rows = scenarios.iter().map(|&scenario| {
                    let outcome = run_scenario(plan, scenario, today());
                    let (text, amount) = result(outcome);
                    view! {
                        <li class="scenario">
                            <StatusIcon passed=outcome.is_enough() />
                            <span class="scenario__name">
                                <strong>{name(scenario)}</strong>
                                <span class="cell-detail">{description(scenario)}</span>
                            </span>
                            <span class="scenario__result">
                                <strong>{text}</strong>
                                <span class="cell-detail">{amount}</span>
                            </span>
                        </li>
                    }
                });
                view! { <ul class="scenarios">{rows.collect_view()}</ul> }
            };
            let assumptions = assumptions_table(&plan.assets);
            let moment = if retired { "gleich im nächsten Jahr" } else { "im letzten Jahr vor der Pensionierung" };
            Some(view! {
                <section class="card">
                    <h2>"Szenarien" <Info about="Szenarien">
                        "Was, wenn deine Anlagen über all die Jahre schlechter oder besser laufen als erwartet? Und was, wenn du gar nicht anlegst? "
                        "Beträge in heutiger Kaufkraft. Das sind Beispiele, keine Vorhersagen."
                    </Info></h2>
                    {list(&Scenario::CASES)}
                    <h3>"Belastungsproben"</h3>
                    <p class="muted">"Dein Base Case, wenn eine einzelne Sache schiefgeht. Der Crash kommt " {moment} "."</p>
                    {list(&Scenario::STRESS_TESTS)}
                    <h3>"Extremereignisse"</h3>
                    <p class="muted">"Sehr selten, aber möglich, ebenfalls " {moment} "."</p>
                    {list(&Scenario::extreme_events(plan))}
                    <More title="Womit gerechnet wird" detail="Rendite und Crash pro Anlage" open=assumptions_open>
                    {assumptions}
                    <p class="muted scenarios__note">
                        "Bei «Nur sparen» behalten Konten ihren Zins, alles andere bringt 0 %. "
                        "Je stärker eine Anlage schwankt, desto weiter liegen Bear und Bull Case auseinander. Rendite und "
                        "Einstufung änderst du unter «Plan». "
                        {if retired {
                            "Nach dem Crash gilt wieder deine Rendite, ohne dass der Verlust aufgeholt wird. "
                        } else {
                            "Nach dem Crash bleibt bis zur Pensionierung keine Zeit, den Verlust aufzuholen. "
                        }}
                    </p>
                    </More>
                </section>
            })
        })
    }
}
