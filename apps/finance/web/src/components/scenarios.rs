//! «Szenarien»: the plan as bear, base and bull case and without investing, and stress tests.

use finanzapp_core::scenarios::{HIGHER_INFLATION, RECOVERY_YEARS, WORLD_ETF_RETURN};
use finanzapp_core::{
    Asset, FinancialPlan, OLDEST_AGE, Outcome, PlanEvaluation, Risk, Scenario, Shock, Trend, run_scenario, run_shock,
    shock_years,
};
use leptos::prelude::*;

use super::info::Info;
use super::modal::Modal;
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

/// One line of the list: what happens, and how the plan ends.
fn scenario_row(title: &str, detail: String, outcome: Outcome) -> impl IntoView + use<> {
    let (text, amount) = result(outcome);
    view! {
        <li class="scenario">
            <StatusIcon passed=outcome.is_enough() />
            <span class="scenario__name">
                <strong>{title.to_owned()}</strong>
                <span class="cell-detail">{detail}</span>
            </span>
            <span class="scenario__result">
                <strong>{text}</strong>
                <span class="cell-detail">{amount}</span>
            </span>
        </li>
    }
}

fn scenario_list(plan: &FinancialPlan, scenarios: &[Scenario]) -> impl IntoView + use<> {
    let rows = scenarios
        .iter()
        .map(|&s| scenario_row(name(s), description(s), run_scenario(plan, s, today())))
        .collect_view();
    view! { <ul class="scenarios">{rows}</ul> }
}

/// The stress tests of working life, with the losses in a year of choice. `chosen` is None
/// until someone chooses: then it is the last year before retirement, the worst moment.
fn stress_tests_by_year(plan: &FinancialPlan, chosen: RwSignal<Option<i32>>) -> impl IntoView + use<> {
    let years = shock_years(plan);
    let now = plan.assumptions.current_year();
    // Without a full year before retirement the losses come in the current one.
    let last = plan.assumptions.retirement_year() - 1;
    let year = {
        let years = years.clone();
        Memo::new(move |_| chosen.get().filter(|y| years.contains(y)).unwrap_or(last))
    };
    let choice = (years.len() > 1).then(|| {
        let buttons = years
            .into_iter()
            .map(|y| {
                let when = match y - now {
                    _ if y == last => "am Schluss".to_owned(),
                    1 => "in 1 Jahr".to_owned(),
                    n => format!("in {n} Jahren"),
                };
                view! {
                    <button type="button" class="moment" class:moment--active=move || year.get() == y
                        aria-pressed=move || (year.get() == y).to_string() on:click=move |_| chosen.set(Some(y))>
                        <strong>{y}</strong>
                        <span>{when}</span>
                    </button>
                }
            })
            .collect_view();
        view! {
            <p class="muted moments__intro">"Wann kommt der Verlust? Am Schluss trifft er am meisten Vermögen."</p>
            <div class="moments" role="group" aria-label="Wann der Verlust kommt">{buttons}</div>
        }
    });
    // What does not depend on the year stands above the choice.
    let (losses, others): (Vec<_>, Vec<_>) = Scenario::stress_tests(plan)
        .into_iter()
        .partition(|s| matches!(s, Scenario::Crash | Scenario::CryptoWorthless));
    let others = scenario_list(plan, &others);
    let plan = plan.clone();
    let rows = move || {
        let year = year.get();
        let shock = |scenario, recovers| run_shock(&plan, Shock { scenario, year, recovers }, today());
        losses
            .iter()
            .map(|&scenario| match scenario {
                Scenario::Crash => {
                    let loss = description(scenario);
                    // At the end there is no time left to recover.
                    let recovered = (year < last).then(|| {
                        scenario_row(
                            "Börsencrash mit Erholung",
                            format!("{loss}, nach {RECOVERY_YEARS} Jahren wieder aufgeholt"),
                            shock(scenario, true),
                        )
                    });
                    let detail = if year < last { format!("{loss}, nichts wird aufgeholt") } else { loss };
                    view! { {scenario_row(name(scenario), detail, shock(scenario, false))} {recovered} }.into_any()
                }
                _ => {
                    let detail = if year < last {
                        format!("fällt auf null, danach sparst du in einen Welt-ETF mit {}", format_percent(WORLD_ETF_RETURN))
                    } else {
                        description(scenario)
                    };
                    scenario_row(name(scenario), detail, shock(scenario, false)).into_any()
                }
            })
            .collect_view()
    };
    view! {
        {others}
        {choice}
        <ul class="scenarios">{rows}</ul>
    }
}

/// Nothing without a need or without money to live off: then there is nothing to compare.
#[component]
pub fn ScenariosCard(#[prop(into)] evaluated: Signal<(FinancialPlan, PlanEvaluation)>) -> impl IntoView {
    // Outside the content, so the choice stays when the figures change.
    let shock_year = RwSignal::new(None::<i32>);
    let show_assumptions = RwSignal::new(false);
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
            let assets = StoredValue::new(plan.assets.clone());
            let stress_tests = if retired {
                view! {
                    <p class="muted">"Dein Base Case, wenn eine einzelne Sache schiefgeht. Verluste kommen gleich im nächsten Jahr."</p>
                    {scenario_list(plan, &Scenario::stress_tests(plan))}
                }.into_any()
            } else {
                let intro = if shock_years(plan).len() > 1 {
                    "Dein Base Case, wenn eine einzelne Sache schiefgeht."
                } else {
                    "Dein Base Case, wenn eine einzelne Sache schiefgeht. Verluste kommen im letzten Jahr vor der Pensionierung."
                };
                view! {
                    <p class="muted">{intro}</p>
                    {stress_tests_by_year(plan, shock_year)}
                }.into_any()
            };
            Some(view! {
                <section class="card">
                    <h2>"Szenarien" <Info about="Szenarien">
                        "Was, wenn deine Anlagen über all die Jahre schlechter oder besser laufen als erwartet? Und was, wenn du gar nicht anlegst? "
                        "Beträge in heutiger Kaufkraft. Das sind Beispiele, keine Vorhersagen."
                    </Info></h2>
                    {scenario_list(plan, &Scenario::CASES)}
                    <h3>"Belastungsproben"</h3>
                    {stress_tests}
                    <button type="button" class="button scenarios__assumptions" on:click=move |_| show_assumptions.set(true)>
                        "Womit gerechnet wird"
                    </button>
                    <Show when=move || show_assumptions.get()>
                        <AssumptionsDialog assets retired on_close=move |()| show_assumptions.set(false) />
                    </Show>
                </section>
            })
        })
    }
}

/// The returns and losses behind the scenarios: for looking up, so not on the overview itself.
#[component]
fn AssumptionsDialog(
    assets: StoredValue<Vec<Asset>>,
    retired: bool,
    #[prop(into)] on_close: Callback<()>,
) -> impl IntoView {
    let crypto = assets.with_value(|assets| assets.iter().any(|a| a.risk() == Risk::Crypto));
    view! {
        <Modal label="Womit gerechnet wird" on_close>
            <div class="close-year stack">
                <h2>"Womit gerechnet wird"</h2>
                {assets.with_value(|assets| assumptions_table(assets))}
                <p class="muted">
                    "Bei «Nur sparen» behalten Konten ihren Zins, alles andere bringt 0 %. "
                    "Je stärker eine Anlage schwankt, desto weiter liegen Bear und Bull Case auseinander. Rendite und "
                    "Einstufung änderst du unter «Plan»."
                </p>
                {if retired {
                    view! {
                        <p class="muted">"Nach dem Crash gilt wieder deine Rendite, ohne dass der Verlust aufgeholt wird."</p>
                    }.into_any()
                } else {
                    view! {
                        <p class="muted">
                            "Mit Erholung sind Aktien und gemischte Anlagen nach " {RECOVERY_YEARS} " Jahren wieder auf dem Stand vor "
                            "dem Crash, danach gilt wieder deine Rendite. Das ist eine Annahme: Es kann auch länger dauern. "
                            "Einzelne Aktien und Krypto erholen sich in dieser Rechnung nicht."
                        </p>
                        {crypto.then(|| view! {
                            <p class="muted">
                                "Ist Krypto auf null, fliesst die Sparrate dafür in einen Welt-ETF. Dafür rechnet die App mit "
                                {format_percent(WORLD_ETF_RETURN)} " pro Jahr, auch das ist eine Annahme."
                            </p>
                        })}
                    }.into_any()
                }}
                <div class="modal__actions">
                    <button type="button" class="button button--primary" on:click=move |_| on_close.run(())>"Schliessen"</button>
                </div>
            </div>
        </Modal>
    }
}
