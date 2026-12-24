//! «Szenarien»: the plan as bear, base and bull case and without investing, and stress tests.

use finanzapp_core::scenarios::{HIGHER_INFLATION, RECOVERY_YEARS};
use finanzapp_core::{
    Asset, FinancialPlan, OLDEST_AGE, Outcome, PlanEvaluation, Risk, Scenario, Shock, Trend, run_scenario, run_shock,
    shock_years,
};
use leptos::prelude::*;

use super::info::{Info, More};
use super::overview::StatusIcon;
use crate::browser::{format_chf, format_percent, format_signed_amount, today};

pub fn name(scenario: Scenario) -> &'static str {
    match scenario {
        Scenario::SavingOnly => "Nur sparen",
        Scenario::Bear => "Bear Case",
        Scenario::Base => "Base Case",
        Scenario::Bull => "Bull Case",
        Scenario::HigherInflation => "Höhere Inflation",
        Scenario::Crash => "Börsencrash",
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
        Outcome::Retired { runs_out_age, until_age, trend, lasts_until_age, left, max_withdrawal, .. } => (
            match (trend, lasts_until_age) {
                (Trend::Grows, _) => "wächst".to_owned(),
                (Trend::Stays, _) => "bleibt etwa gleich".to_owned(),
                (Trend::Shrinks, Some(age)) => format!("reicht bis Alter {age}"),
                (Trend::Shrinks, None) => format!("reicht über {OLDEST_AGE} hinaus"),
            },
            if runs_out_age.is_some() {
                format!("bis {until_age}: höchstens {} Entnahme", format_chf(max_withdrawal))
            } else {
                format!("mit {until_age}: {}", format_chf(left))
            },
        ),
    }
}

/// What the scenarios assume for each asset, so an estimate that is wrong stands out.
fn assumptions_table(assets: &[Asset]) -> impl IntoView + use<> {
    let rows = assets
        .iter()
        .map(|asset| {
            let crash = match asset.risk().crash_loss() {
                0.0 => "–".to_owned(),
                loss => format!("−{}", format_loss(loss)),
            };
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
                    <td class="num">{crash}</td>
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
                    </tr>
                </thead>
                <tbody>{rows}</tbody>
            </table>
        </div>
    }
}

/// A crash or the end of crypto at different moments of working life, with and without
/// recovery; None if there is only one moment left.
fn moments_table(plan: &FinancialPlan) -> Option<impl IntoView + use<>> {
    let years = shock_years(plan);
    if years.len() < 2 {
        return None;
    }
    let crypto = Scenario::stress_tests(plan).contains(&Scenario::CryptoWorthless);
    let columns: Vec<(&str, Scenario, bool)> = [
        ("Crash ohne Erholung", Scenario::Crash, false),
        ("Crash mit Erholung", Scenario::Crash, true),
        ("Krypto auf null", Scenario::CryptoWorthless, false),
    ]
    .into_iter()
    .filter(|(_, scenario, _)| crypto || *scenario != Scenario::CryptoWorthless)
    .collect();
    let cell = |scenario, year, recovers| match run_shock(plan, Shock { scenario, year, recovers }, today()) {
        Outcome::Working { coverage, surplus_monthly } => Some(view! {
            <td class="num">
                <strong>{format!("{:.0}%", (coverage * 100.0).floor())}</strong>
                <span class="cell-detail" class:negative=surplus_monthly < 0.0>{format_signed_amount(surplus_monthly)}</span>
            </td>
        }),
        Outcome::Retired { .. } => None,
    };
    let (now, retirement) = (plan.assumptions.current_year(), plan.assumptions.retirement_year());
    let rows = years
        .iter()
        .map(|&year| {
            let when = match year - now {
                _ if year == retirement - 1 => "zuletzt".to_owned(),
                1 => "in 1 Jahr".to_owned(),
                n => format!("in {n} Jahren"),
            };
            let cells = columns.iter().map(|&(_, scenario, recovers)| cell(scenario, year, recovers)).collect_view();
            view! { <tr><td>{year} <span class="cell-detail">{when}</span></td>{cells}</tr> }
        })
        .collect_view();
    let heads = columns.iter().map(|&(title, ..)| view! { <th class="num">{title}</th> }).collect_view();
    Some(view! {
        <p class="muted">
            "So viel vom Bedarf ist gedeckt, je nachdem, in welchem Jahr es passiert. Darunter Reserve oder Lücke in CHF pro Monat."
        </p>
        <div class="table-scroll">
            <table class="table moments-table">
                <thead><tr><th>"Jahr"</th>{heads}</tr></thead>
                <tbody>{rows}</tbody>
            </table>
        </div>
        <p class="muted scenarios__note">
            "Ein früher Verlust trifft nur, was bis dahin gespart ist. Mit Erholung sind Aktien und gemischte Anlagen nach "
            {RECOVERY_YEARS} " Jahren wieder auf dem Stand vor dem Crash, danach gilt wieder deine Rendite. Das ist eine "
            "Annahme: Es kann auch länger dauern. Einzelne Aktien und Krypto erholen sich in dieser Rechnung nicht."
            {crypto.then_some(" Ist Krypto auf null, legst du die Sparrate dafür zur Seite, ohne Rendite.")}
        </p>
    })
}

/// Nothing without a need or without money to live off: then there is nothing to compare.
#[component]
pub fn ScenariosCard(#[prop(into)] evaluated: Signal<(FinancialPlan, PlanEvaluation)>) -> impl IntoView {
    // Outside the content, so what is unfolded stays so when the figures change.
    let (moments_open, assumptions_open) = (RwSignal::new(false), RwSignal::new(false));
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
            let moments = (!retired).then(|| moments_table(plan)).flatten();
            let moment = if retired { "gleich im nächsten Jahr" } else { "im letzten Jahr vor der Pensionierung" };
            Some(view! {
                <section class="card">
                    <h2>"Szenarien" <Info about="Szenarien">
                        "Was, wenn deine Anlagen über all die Jahre schlechter oder besser laufen als erwartet? Und was, wenn du gar nicht anlegst? "
                        "Beträge in heutiger Kaufkraft. Das sind Beispiele, keine Vorhersagen."
                    </Info></h2>
                    {list(&Scenario::CASES)}
                    <h3>"Belastungsproben"</h3>
                    <p class="muted">"Dein Base Case, wenn eine einzelne Sache schiefgeht. Verluste kommen " {moment} "."</p>
                    {list(&Scenario::stress_tests(plan))}
                    {moments.map(|table| view! {
                        <More title="Wenn es früher passiert" detail="Verschiedene Jahre, mit und ohne Erholung" open=moments_open>
                            {table}
                        </More>
                    })}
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
