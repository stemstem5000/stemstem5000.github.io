//! «Szenarien»: the plan as bear, base and bull case and without investing, single events
//! going wrong, and moving to safety before retirement.

use finanzapp_core::scenarios::{HIGHER_INFLATION, RECOVERY_YEARS, SAFE_RETURN, WORLD_ETF_RETURN};
use finanzapp_core::{
    Asset, FinancialPlan, OLDEST_AGE, Outcome, PlanEvaluation, Risk, Scenario, Shift, Shock, Trend,
    emergency_fund_return, run_event, run_scenario, run_shift, run_shock, shift_periods, shock_years,
};
use leptos::html::Div;
use leptos::prelude::*;
use spaces_web::tabs::slide_marker;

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
    let account_return = emergency_fund_return(assets);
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
                        .map(|s| view! { <td class="num">{format_percent(s.expected_return(asset, account_return))}</td> })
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

/// One line of the list: what happens, and how the plan ends. With `full`, the coverage a full
/// bar stands for, a bar shows how much of the need is covered.
fn scenario_row(title: &str, detail: String, outcome: Outcome, full: Option<f64>) -> impl IntoView + use<> {
    let (text, amount) = result(outcome);
    let bar = match (outcome, full) {
        (Outcome::Working { coverage, .. }, Some(full)) => {
            let width = |share: f64| format!("{:.1}%", (share / full * 100.0).clamp(0.0, 100.0));
            Some(view! {
                <span class="scenario__bar" class:scenario__bar--gap=!outcome.is_enough() aria-hidden="true">
                    <span style:width=width(coverage)></span>
                    <i style:left=width(1.0)></i>
                </span>
            })
        }
        _ => None,
    };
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
            {bar}
        </li>
    }
}

/// The cases side by side, with bars on one scale in working life.
fn case_list(plan: &FinancialPlan) -> impl IntoView + use<> {
    let outcomes = Scenario::CASES.map(|s| (s, run_scenario(plan, s, today())));
    // Far more than needed is cut off, so the others stay readable.
    let full = outcomes
        .iter()
        .filter_map(|(_, o)| if let Outcome::Working { coverage, .. } = o { Some(*coverage) } else { None })
        .fold(1.0, f64::max)
        .min(2.0);
    let rows = outcomes.map(|(s, outcome)| scenario_row(name(s), description(s), outcome, Some(full))).collect_view();
    view! {
        <ul class="scenarios">{rows}</ul>
        {matches!(outcomes[0].1, Outcome::Working { .. }).then(|| view! {
            <p class="muted scenarios__note">"Der Strich im Balken ist dein Bedarf."</p>
        })}
    }
}

/// A small switch at the right of a card's title.
#[component]
fn Switch(label: &'static str, options: Vec<String>, active: RwSignal<usize>) -> impl IntoView {
    let row = NodeRef::<Div>::new();
    slide_marker(move || row.get().map(Into::into), move || active.track());
    view! {
        <div class="tabs tabs--case" role="group" aria-label=label node_ref=row>
            {options.into_iter().enumerate().map(|(i, option)| view! {
                <button type="button" class="tab" class:tab--active=move || active.get() == i
                    aria-pressed=move || (active.get() == i).to_string() on:click=move |_| active.set(i)>
                    {option}
                </button>
            }).collect_view()}
        </div>
    }
}

/// The case chosen for the events, by its position in [`Scenario::EVENT_CASES`].
fn event_case(active: usize) -> Scenario {
    Scenario::EVENT_CASES.get(active).copied().unwrap_or(Scenario::Base)
}

/// What the events are compared with: the same case without any of them.
fn without_event(plan: &FinancialPlan, case: Scenario) -> impl IntoView + use<> {
    let detail = format!("nur der {}", name(case));
    scenario_row("Ohne Ereignis", detail, run_scenario(plan, case, today()), None)
}

/// The events in retirement: losses come in the next year.
fn events_retired(plan: &FinancialPlan, case: RwSignal<usize>) -> impl IntoView + use<> {
    let plan = plan.clone();
    move || {
        let case = event_case(case.get());
        let rows = Scenario::stress_tests(&plan)
            .into_iter()
            .map(|s| scenario_row(name(s), description(s), run_event(&plan, case, s, today()), None))
            .collect_view();
        view! { <ul class="scenarios">{without_event(&plan, case)} {rows}</ul> }
    }
}

/// The events of working life, with the losses in a year of choice. `chosen` is None
/// until someone chooses: then it is the last year before retirement, the worst moment.
fn events_by_year(plan: &FinancialPlan, chosen: RwSignal<Option<i32>>, case: RwSignal<usize>) -> impl IntoView + use<> {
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
    let steady = {
        let plan = plan.clone();
        move || {
            let case = event_case(case.get());
            let rows = others
                .iter()
                .map(|&s| scenario_row(name(s), description(s), run_event(&plan, case, s, today()), None))
                .collect_view();
            view! { {without_event(&plan, case)} {rows} }
        }
    };
    let plan = plan.clone();
    let rows = move || {
        let (year, case) = (year.get(), event_case(case.get()));
        losses
            .iter()
            .map(|&scenario| {
                let detail = match scenario {
                    // At the end there is no time left to recover or to save anew.
                    _ if year >= last => description(scenario),
                    Scenario::Crash => {
                        format!("{} und erholen sich danach in {RECOVERY_YEARS} Jahren", description(scenario))
                    }
                    _ => format!(
                        "fällt auf null, danach sparst du in einen Welt-ETF mit {}",
                        format_percent(case.world_etf_return())
                    ),
                };
                scenario_row(name(scenario), detail, run_shock(&plan, Shock { scenario, case, year }, today()), None)
            })
            .collect_view()
    };
    view! {
        <ul class="scenarios">{steady}</ul>
        {choice}
        <ul class="scenarios">{rows}</ul>
    }
}

/// The shares to compare that are safe in the last year before retirement.
const SAFE_SHARES: [(f64, &str); 4] =
    [(0.0, "Nichts"), (0.25, "Ein Viertel"), (0.5, "Die Hälfte"), (0.75, "Drei Viertel")];

fn working_figures(outcome: Outcome) -> (f64, f64) {
    match outcome {
        Outcome::Working { coverage, surplus_monthly } => (coverage, surplus_monthly),
        Outcome::Retired { .. } => (0.0, 0.0),
    }
}

/// The coverage, and per month how far it is from not moving anything.
fn shift_cell(outcome: Outcome, unchanged: Outcome, is_first: bool) -> impl IntoView + use<> {
    let (coverage, surplus) = working_figures(outcome);
    let detail = if is_first {
        if surplus >= 0.0 {
            format!("{} Reserve", format_chf(surplus))
        } else {
            format!("{} fehlen", format_chf(-surplus))
        }
    } else {
        let change = surplus - working_figures(unchanged).1;
        format!("{}{}", if change < 0.0 { "−" } else { "+" }, format_chf(change.abs()))
    };
    view! {
        <td class="num">
            <strong class=if outcome.is_enough() { "shift--enough" } else { "shift--short" }>
                {format!("{:.0}%", (coverage * 100.0).floor())}
            </strong>
            <span class="cell-detail">{detail}</span>
        </td>
    }
}

/// «Vor der Pensionierung umschichten»: what moving to safety costs if all goes well, and what
/// it saves in a crash at the end.
fn shift_card(plan: &FinancialPlan, active: RwSignal<usize>) -> Option<AnyView> {
    let periods = shift_periods(plan);
    let last_period = *periods.last()?;
    let options: Vec<String> = periods.iter().map(|years| format!("{years} Jahre")).collect();
    let switch = (periods.len() > 1).then(|| view! { <Switch label="Über wie viele Jahre" options active /> });
    let plan = plan.clone();
    let content = move || {
        let years = periods.get(active.get()).copied().unwrap_or(last_period);
        let outcomes = SAFE_SHARES.map(|(share, label)| (label, run_shift(&plan, Shift { share, years }, today())));
        let unchanged = outcomes[0].1;
        let half = outcomes[2].1;
        let cost = working_figures(unchanged.usual).1 - working_figures(half.usual).1;
        let gain = working_figures(half.crash).1 - working_figures(unchanged.crash).1;
        // Not for assets that bring less than what is safe, or that lose nothing worth mentioning.
        let conclusion = (cost >= 0.5 && gain >= 0.5).then(|| {
            view! {
                <p class="shift__conclusion">
                    "Die Hälfte umschichten kostet dich " <strong>{format_chf(cost)} " pro Monat"</strong>
                    ", wenn alles normal läuft. Kommt am Schluss ein Crash, hast du dafür "
                    <strong>{format_chf(gain)} " pro Monat"</strong> " mehr."
                </p>
            }
        });
        let rows = outcomes
            .into_iter()
            .enumerate()
            .map(|(i, (label, outcome))| {
                view! {
                    <tr>
                        <td>{label}</td>
                        {shift_cell(outcome.usual, unchanged.usual, i == 0)}
                        {shift_cell(outcome.crash, unchanged.crash, i == 0)}
                    </tr>
                }
            })
            .collect_view();
        let first = plan.assumptions.retirement_year() - years;
        view! {
            <p class="muted">
                {if years == 1 { format!("Du verschiebst {first} einen Teil") } else { format!("Du verschiebst ab {first} jedes Jahr einen Teil") }}
                " deiner schwankenden Anlagen in sichere, zum Beispiel aufs Konto oder in Obligationen. Was bringt das?"
            </p>
            {conclusion}
            <div class="table-scroll">
                <table class="table shift-table">
                    <thead>
                        <tr>
                            <th>"Am Schluss sicher"</th>
                            <th class="num">"Ohne Crash"</th>
                            <th class="num">"Mit Crash"</th>
                        </tr>
                    </thead>
                    <tbody>{rows}</tbody>
                </table>
            </div>
        }
    };
    Some(view! {
        <section class="card">
            <div class="card__head">
                <h2>"Umschichten vor der Pensionierung" <Info about="Umschichten vor der Pensionierung">
                    "Prozent: wie viel deines Bedarfs gedeckt ist. Darunter der Unterschied pro Monat zu «Nichts», in heutiger "
                    "Kaufkraft. Sichere Anlagen bringen in dieser Rechnung " {format_percent(SAFE_RETURN)}
                    " pro Jahr und verlieren im Crash nichts. Der Crash kommt im letzten Jahr vor der Pensionierung. Umgeschichtet "
                    "wird in gleichen Schritten. Steuern und Gebühren sind nicht dabei. Auch nach der Pensionierung bleibt Geld "
                    "lange angelegt, ein Teil des Verlusts kann sich also noch erholen."
                </Info></h2>
                {switch}
            </div>
            {content}
        </section>
    }.into_any())
}

/// Nothing without a need or without money to live off: then there is nothing to compare.
#[component]
pub fn ScenariosCard(#[prop(into)] evaluated: Signal<(FinancialPlan, PlanEvaluation)>) -> impl IntoView {
    // Outside the content, so the choices stay when the figures change.
    let shock_year = RwSignal::new(None::<i32>);
    let case = RwSignal::new(1);
    let shift_period = RwSignal::new(0);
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
            let (when, events) = if retired {
                (" Verluste kommen gleich im nächsten Jahr.", events_retired(plan, case).into_any())
            } else {
                let when = if shock_years(plan).len() > 1 { "" } else { " Verluste kommen im letzten Jahr vor der Pensionierung." };
                (when, events_by_year(plan, shock_year, case).into_any())
            };
            let cases = Scenario::EVENT_CASES.map(|s| name(s).trim_end_matches(" Case").to_owned()).to_vec();
            Some(view! {
                <section class="card">
                    <h2>"Szenarien" <Info about="Szenarien">
                        "Was, wenn deine Anlagen über all die Jahre schlechter oder besser laufen als erwartet? Und was, wenn du gar nicht anlegst? "
                        "Beträge in heutiger Kaufkraft. Das sind Beispiele, keine Vorhersagen."
                    </Info></h2>
                    {case_list(plan)}
                    <button type="button" class="button scenarios__assumptions" on:click=move |_| show_assumptions.set(true)>
                        "Womit gerechnet wird"
                    </button>
                    <Show when=move || show_assumptions.get()>
                        <AssumptionsDialog assets retired on_close=move |()| show_assumptions.set(false) />
                    </Show>
                </section>
                <section class="card">
                    <div class="card__head">
                        <h2>"Einzelereignisse"</h2>
                        <Switch label="Szenario der Einzelereignisse" options=cases active=case />
                    </div>
                    <p class="muted">"Eine einzelne Sache geht schief. Oben rechts wählst du, wie es sonst läuft." {when}</p>
                    {events}
                </section>
                {shift_card(plan, shift_period)}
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
                    "Bei «Nur sparen» liegt alles, was du frei angelegt hast, auf einem Konto mit dem Zins deines Notgroschens. "
                    "Die Säule 3a bleibt, bringt aber nur denselben Zins. "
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
                            "Nach einem Crash sind Aktien und gemischte Anlagen nach " {RECOVERY_YEARS} " Jahren wieder auf dem Stand "
                            "davor, danach gilt wieder deine Rendite. Das ist eine Annahme: Es kann auch länger dauern. "
                            "Einzelne Aktien und Krypto erholen sich in dieser Rechnung nicht."
                        </p>
                        {crypto.then(|| view! {
                            <p class="muted">
                                "Ist Krypto auf null, fliesst die Sparrate dafür in einen Welt-ETF. Dafür rechnet die App mit "
                                {format_percent(WORLD_ETF_RETURN)} " pro Jahr, im Bear und Bull Case mit 2 Prozentpunkten weniger oder mehr. Auch das ist eine Annahme."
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
