//! «Szenarien»: the plan as bear, base and bull case and without investing, single events
//! going wrong, moving into bonds, and crypto or single stocks compared with a world ETF.

use finanzapp_core::levers::{BOND_RETURN, BOND_VOLATILITY};
use finanzapp_core::scenarios::{HIGHER_INFLATION, RECOVERY_YEARS, WORLD_ETF_RETURN};
use finanzapp_core::shift::BOND_CRASH_LOSS;
use finanzapp_core::shown_name;
use finanzapp_core::{
    Asset, BOND_SHARES, COMPARED, FinancialPlan, FundComparison, FundStrategy, Likelihood, OLDEST_AGE, Outcome,
    PlanEvaluation, Risk, Scenario, Shift, Shock, Trend, broad_fund_return, can_shift, chance_of_event,
    chance_of_shift, compare_with_fund, emergency_fund_return, run_event, run_scenario, run_shift, run_shock,
    shift_periods, shock_years,
};
use leptos::html::Div;
use leptos::prelude::*;
use spaces_core::lang::tr;
use spaces_core::trf;
use spaces_web::tabs::slide_marker;

use super::info::Info;
use super::modal::Modal;
use super::overview::StatusIcon;
use crate::browser::{format_amount, format_chf, format_percent, format_whole_percent, today};

pub fn name(scenario: Scenario) -> &'static str {
    match scenario {
        Scenario::SavingOnly => tr("Nur sparen", "Saving only"),
        Scenario::Bear => tr("Bear Case", "Bear case"),
        Scenario::Base => tr("Base Case", "Base case"),
        Scenario::Bull => tr("Bull Case", "Bull case"),
        Scenario::HigherInflation => tr("Höhere Inflation", "Higher inflation"),
        Scenario::Crash => tr("Börsencrash", "Stock market crash"),
        Scenario::CryptoWorthless => tr("Krypto wird wertlos", "Crypto becomes worthless"),
    }
}

fn format_loss(loss: f64) -> String {
    format!("{:.0}%", loss * 100.0)
}

pub fn description(scenario: Scenario) -> String {
    match scenario {
        Scenario::SavingOnly => {
            tr("alles auf dem Konto, nichts angelegt", "everything in an account, nothing invested").to_owned()
        }
        Scenario::Bear => tr("es läuft schlechter: tiefere Renditen", "things go worse: lower returns").to_owned(),
        Scenario::Base => tr("dein Plan, wie eingegeben", "your plan as entered").to_owned(),
        Scenario::Bull => tr("es läuft besser: höhere Renditen", "things go better: higher returns").to_owned(),
        Scenario::HigherInflation => {
            trf!(
                "jedes Jahr {} Prozentpunkte mehr",
                "{} percentage points more every year",
                (HIGHER_INFLATION * 1000.0).round() / 10.0
            )
        }
        Scenario::Crash => trf!("Aktien verlieren {}", "stocks lose {}", format_loss(Risk::Stocks.crash_loss())),
        Scenario::CryptoWorthless => {
            tr("Krypto fällt auf null, der Rest läuft normal", "crypto falls to zero, everything else goes as normal")
                .to_owned()
        }
    }
}

/// The result in words and the amount per month that goes with it.
fn result(outcome: Outcome) -> (String, String) {
    match outcome {
        Outcome::Working { coverage, surplus_monthly } => (
            trf!("{:.0}% gedeckt", "{:.0}% covered", (coverage * 100.0).floor()),
            if surplus_monthly >= 0.0 {
                trf!("{} pro Monat Reserve", "{} per month in reserve", format_chf(surplus_monthly))
            } else {
                trf!("{} pro Monat fehlen", "{} per month missing", format_chf(-surplus_monthly))
            },
        ),
        Outcome::Retired { runs_out_age, until_age, trend, lasts_until_age, left, max_withdrawal, .. } => (
            match (trend, lasts_until_age) {
                (Trend::Grows, _) => tr("wächst", "grows").to_owned(),
                (Trend::Stays, _) => tr("bleibt etwa gleich", "stays about the same").to_owned(),
                (Trend::Shrinks, Some(age)) => trf!("reicht bis Alter {age}", "lasts until age {age}"),
                (Trend::Shrinks, None) => trf!("reicht über {OLDEST_AGE} hinaus", "lasts beyond {OLDEST_AGE}"),
            },
            if runs_out_age.is_some() {
                trf!(
                    "bis {until_age}: höchstens {} Entnahme",
                    "until {until_age}: withdraw at most {}",
                    format_chf(max_withdrawal)
                )
            } else {
                trf!("mit {until_age}: {}", "at {until_age}: {}", format_chf(left))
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
                        {shown_name(&asset.name).to_owned()}
                        <span class="cell-detail">
                            {asset.chosen_risk().is_none().then_some(tr("geschätzt: ", "estimated: "))} {asset.risk().label()}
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
                        <th>{tr("Rendite p.a.", "Return per year")}</th>
                        {Scenario::CASES.map(|s| view! { <th class="num">{name(s).trim_end_matches(tr(" Case", " case"))}</th> }).collect_view()}
                        <th class="num">{tr("Crash", "Crash")}</th>
                    </tr>
                </thead>
                <tbody>{rows}</tbody>
            </table>
        </div>
    }
}

/// The share of the runs in which the money lasts, and what it is without the event.
#[derive(Clone, Copy)]
struct Chance {
    share: f64,
    usual: Option<f64>,
}

impl Chance {
    fn of(
        plan: &FinancialPlan,
        case: Scenario,
        event: Option<Scenario>,
        year: i32,
        usual: Option<f64>,
    ) -> Option<Self> {
        chance_of_event(plan, case, event, year, today()).map(|likely| Self { share: likely.lasts, usual })
    }

    fn text(self) -> String {
        let share = format_whole_percent(self.share);
        match self.usual.map(format_whole_percent) {
            Some(usual) if usual == share => {
                trf!("Geld reicht unverändert in {share} der Verläufe", "Money still lasts in {share} of the courses")
            }
            Some(usual) => {
                trf!(
                    "Geld reicht in {share} statt {usual} der Verläufe",
                    "Money lasts in {share} instead of {usual} of the courses"
                )
            }
            None => trf!("Geld reicht in {share} der Verläufe", "Money lasts in {share} of the courses"),
        }
    }
}

/// One line of the list: what happens, and how the plan ends. With `full`, the coverage a full
/// bar stands for, a bar shows how much of the need is covered; `chance` is how likely it lasts.
fn scenario_row(
    title: &str,
    detail: String,
    outcome: Outcome,
    full: Option<f64>,
    chance: Option<Chance>,
) -> impl IntoView + use<> {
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
            {chance.map(|c| view! { <span class="scenario__chance">{c.text()}</span> })}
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
    let rows =
        outcomes.map(|(s, outcome)| scenario_row(name(s), description(s), outcome, Some(full), None)).collect_view();
    view! {
        <ul class="scenarios">{rows}</ul>
        {matches!(outcomes[0].1, Outcome::Working { .. }).then(|| view! {
            <p class="muted scenarios__note">{tr("Der Strich im Balken ist dein Bedarf.", "The line in the bar is what you need.")}</p>
        })}
    }
}

/// A switch between a few choices, small at the right of a card's title.
#[component]
pub(super) fn Switch(
    label: &'static str,
    options: Vec<String>,
    #[prop(into)] active: Signal<usize>,
    #[prop(into)] on_choose: Callback<usize>,
    /// As wide as the card, instead of beside its title.
    #[prop(optional)]
    wide: bool,
) -> impl IntoView {
    let row = NodeRef::<Div>::new();
    slide_marker(move || row.get().map(Into::into), move || active.track());
    view! {
        <div class="tabs tabs--case" class:tabs--wide=wide role="group" aria-label=label node_ref=row>
            {options.into_iter().enumerate().map(|(i, option)| view! {
                <button type="button" class="tab" class:tab--active=move || active.get() == i
                    aria-pressed=move || (active.get() == i).to_string() on:click=move |_| on_choose.run(i)>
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
fn without_event(plan: &FinancialPlan, case: Scenario, usual: Option<Chance>) -> impl IntoView + use<> {
    let detail = trf!("nur der {}", "only the {}", name(case));
    scenario_row(tr("Ohne Ereignis", "Without an event"), detail, run_scenario(plan, case, today()), None, usual)
}

/// The events that go with a year, and what lasts all along, like a higher inflation.
fn losses_and_others(plan: &FinancialPlan) -> (Vec<Scenario>, Vec<Scenario>) {
    Scenario::stress_tests(plan).into_iter().partition(|s| matches!(s, Scenario::Crash | Scenario::CryptoWorthless))
}

/// The events in retirement: losses come in the next year.
fn events_retired(plan: &FinancialPlan, case: RwSignal<usize>) -> impl IntoView + use<> {
    let plan = plan.clone();
    move || {
        let case = event_case(case.get());
        let usual = Chance::of(&plan, case, None, 0, None);
        let (losses, others) = losses_and_others(&plan);
        let rows = losses
            .into_iter()
            .chain(others)
            .map(|s| {
                let chance = Chance::of(&plan, case, Some(s), 0, usual.map(|c| c.share));
                scenario_row(name(s), description(s), run_event(&plan, case, s, today()), None, chance)
            })
            .collect_view();
        view! { <ul class="scenarios">{without_event(&plan, case, usual)} {rows}</ul> }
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
        let options = years.iter().map(ToString::to_string).collect();
        let active = {
            let years = years.clone();
            Signal::derive(move || years.iter().position(|y| *y == year.get()).unwrap_or(0))
        };
        let when = move || match year.get() {
            y if y == last => trf!(
                "Der Verlust kommt {y}, im letzten Jahr vor der Pensionierung. Dann trifft er am meisten Vermögen.",
                "The loss comes in {y}, the last year before retirement. Then it hits the most wealth."
            ),
            y if y - now == 1 => trf!("Der Verlust kommt {y}, in 1 Jahr.", "The loss comes in {y}, in 1 year."),
            y => trf!("Der Verlust kommt {y}, in {} Jahren.", "The loss comes in {y}, in {} years.", y - now),
        };
        view! {
            <Switch label=tr("Jahr des Verlusts", "Year of the loss") options active wide=true
                on_choose=move |i: usize| chosen.set(years.get(i).copied()) />
            <p class="muted events__when">{when}</p>
        }
    });
    let (losses, others) = losses_and_others(plan);
    // Does not depend on the year, so choosing one need not calculate it again.
    let usual = {
        let plan = plan.clone();
        Memo::new(move |_| Chance::of(&plan, event_case(case.get()), None, last, None).map(|c| c.share))
    };
    let without = {
        let plan = plan.clone();
        move || without_event(&plan, event_case(case.get()), usual.get().map(|share| Chance { share, usual: None }))
    };
    let steady = {
        let plan = plan.clone();
        move || {
            let case = event_case(case.get());
            others
                .iter()
                .map(|&s| {
                    let chance = Chance::of(&plan, case, Some(s), last, usual.get());
                    scenario_row(name(s), description(s), run_event(&plan, case, s, today()), None, chance)
                })
                .collect_view()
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
                        trf!(
                            "{} und erholen sich danach in {RECOVERY_YEARS} Jahren",
                            "{} and recover within {RECOVERY_YEARS} years",
                            description(scenario)
                        )
                    }
                    _ => trf!(
                        "fällt auf null, danach sparst du in einen Welt-ETF mit {}",
                        "falls to zero, after that you save in a world ETF with {}",
                        format_percent(case.world_etf_return())
                    ),
                };
                let chance = Chance::of(&plan, case, Some(scenario), year, usual.get());
                scenario_row(
                    name(scenario),
                    detail,
                    run_shock(&plan, Shock { scenario, case, year }, today()),
                    None,
                    chance,
                )
            })
            .collect_view()
    };
    view! {
        {choice}
        <ul class="scenarios">{without} {rows} {steady}</ul>
    }
}

fn strategy_name(strategy: FundStrategy) -> String {
    match strategy {
        FundStrategy::Keep => tr("Behalten", "Keep").into(),
        FundStrategy::AtMost(share) => trf!("Höchstens {}", "At most {}", format_whole_percent(share)),
        FundStrategy::NewMoneyToFund => tr("Neues Geld in ETF", "New money to ETF").into(),
        FundStrategy::AllToFund => tr("Alles in ETF", "Everything to ETF").into(),
    }
}

/// «Krypto oder Welt-ETF», the same for single stocks: what keeping them, taking gains or moving to a fund brings and
/// costs. Return and safety side by side, without a verdict.
fn fund_card(plan: &FinancialPlan, kind: Risk) -> Option<AnyView> {
    let FundComparison { kind, outcomes, beats_fund, until_age, retirement_age } =
        compare_with_fund(plan, kind, today())?;
    let crypto = kind == Risk::Crypto;
    let thousands = |amount: f64| format_amount((amount / 1000.0).round());
    let rows = outcomes
        .into_iter()
        .map(|o| {
            view! {
                <tr>
                    <td>{strategy_name(o.strategy)}</td>
                    <td class="num">{thousands(o.low)}</td>
                    <td class="num">{thousands(o.middle)}</td>
                    <td class="num">{thousands(o.high)}</td>
                    <td class="num"><strong>{format_whole_percent(o.lasts)}</strong></td>
                </tr>
            }
        })
        .collect_view();
    let end_age = retirement_age.unwrap_or(until_age);
    let beats_fund = format_whole_percent(beats_fund);
    let wins = if crypto {
        trf!(
            "Bis {end_age} bringt Krypto in {beats_fund} der Börsenverläufe mehr als der ETF.",
            "Until {end_age} crypto brings more than the ETF in {beats_fund} of the courses of the markets."
        )
    } else {
        trf!(
            "Bis {end_age} bringen einzelne Aktien in {beats_fund} der Börsenverläufe mehr als der ETF.",
            "Until {end_age} single stocks bring more than the ETF in {beats_fund} of the courses of the markets."
        )
    };
    let amounts = match retirement_age {
        Some(age) => trf!(
            "Dein ganzes Vermögen mit {age}, in 1000 Franken und heutiger Kaufkraft:",
            "Your whole wealth at {age}, in 1000 francs and today's purchasing power:"
        ),
        None => trf!(
            "Was mit {until_age} übrig bleibt, in 1000 Franken und heutiger Kaufkraft:",
            "What is left at {until_age}, in 1000 francs and today's purchasing power:"
        ),
    };
    let fund_return = format_percent(broad_fund_return(plan));
    let volatility = format_whole_percent(kind.volatility());
    let (title, column, intro, limit, ups_and_downs) = if crypto {
        (
            tr("Krypto oder Welt-ETF", "Crypto or world ETF"),
            tr("Krypto", "Crypto"),
            tr(
                "Krypto bringt die Chance auf sehr viel mehr, der ETF mehr Sicherheit. Mit einer Obergrenze nimmst du Gewinne mit und bleibst trotzdem dabei.",
                "Crypto brings the chance of very much more, the ETF more safety. With a limit you take gains and still stay in.",
            ),
            tr(
                "«Höchstens 10%» heisst Gewinne mitnehmen: Ist Krypto am Jahresanfang mehr als 10% deiner Anlagen (ohne Notgroschen), geht der Rest in den ETF. ",
                "“At most 10%” means taking gains: if crypto is more than 10% of your investments (without the emergency fund) at the beginning of a year, the rest goes into the ETF. ",
            ),
            trf!("Krypto schwankt um {volatility}. ", "Crypto goes up and down by {volatility}. "),
        )
    } else {
        (
            tr("Einzelne Aktien oder Welt-ETF", "Single stocks or world ETF"),
            tr("Einzelne Aktien", "Single stocks"),
            tr(
                "Einzelne Aktien bringen die Chance auf mehr, der ETF verteilt das Risiko auf viele Firmen. Mit einer Obergrenze nimmst du Gewinne mit und bleibst trotzdem dabei.",
                "Single stocks bring the chance of more, the ETF spreads the risk over many companies. With a limit you take gains and still stay in.",
            ),
            tr(
                "«Höchstens 10%» heisst Gewinne mitnehmen: Sind einzelne Aktien am Jahresanfang mehr als 10% deiner Anlagen (ohne Notgroschen), geht der Rest in den ETF. ",
                "“At most 10%” means taking gains: if single stocks are more than 10% of your investments (without the emergency fund) at the beginning of a year, the rest goes into the ETF. ",
            ),
            trf!("Einzelne Aktien schwanken um {volatility}. ", "Single stocks go up and down by {volatility}. "),
        )
    };
    Some(view! {
        <section class="card">
            <h2>{title} <Info about=title>
                {limit}
                {tr("Schlecht und gut: Je 1 von 10 Verläufen endet noch tiefer oder noch höher. Mitte: Die Hälfte liegt darunter. ", "Bad and good: 1 in 10 courses each ends even lower or even higher. Middle: half are below. ")}
                {tr("Alles hängt daran, ob deine erwartete Rendite stimmt. ", "Everything depends on whether your expected return is right. ")}
                {trf!("Der ETF bringt hier {fund_return} pro Jahr, wie dein grösster Fonds, höchstens aber 7%. ", "The ETF brings {fund_return} per year here, like your largest fund, but at most 7%. ")} {ups_and_downs}
                {tr("Nach den Kosten, die du unter «Plan» einträgst, ohne Steuern auf Erträge. Keine Anlageempfehlung.", "After the costs you enter under “Plan”, without taxes on income from it. Not investment advice.")}
            </Info></h2>
            <p>{intro}</p>
            <p>{wins}</p>
            {crypto.then(|| view! {
                <p class="muted">{tr("Deine erwartete Rendite gilt hier als Base Case. Dass Krypto auf null fallen kann, ist in den Prozenten nicht eingerechnet, denn wie wahrscheinlich das ist, weiss niemand. Was es für dich hiesse, steht unter «Einzelereignisse».", "Your expected return is the base case here. That crypto may fall to zero is not included in the percentages, as nobody knows how likely it is. What it would mean for you is under “Single events”.")}</p>
            })}
            <p class="muted">{amounts}</p>
            <div class="table-scroll">
                <table class="table shift-table">
                    <thead>
                        <tr>
                            <th>{column}</th>
                            <th class="num">{tr("Schlecht", "Bad")}</th>
                            <th class="num">{tr("Mitte", "Middle")}</th>
                            <th class="num">{tr("Gut", "Good")}</th>
                            <th class="num">{trf!("Reicht bis {until_age}", "Lasts until {until_age}")}</th>
                        </tr>
                    </thead>
                    <tbody>{rows}</tbody>
                </table>
            </div>
        </section>
    }.into_any())
}

fn bonds_name(share: f64) -> String {
    if share == 0.0 {
        tr("Nichts", "Nothing").into()
    } else {
        trf!("{} Anleihen", "{} bonds", format_whole_percent(share))
    }
}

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
            trf!("{} Reserve", "{} in reserve", format_chf(surplus))
        } else {
            trf!("{} fehlen", "{} missing", format_chf(-surplus))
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

/// What bonds are assumed to do, for the explanations.
fn assumed() -> String {
    trf!(
        "Anleihen bringen in dieser Rechnung {} pro Jahr, etwa so viel wie zurzeit gute Anleihen in Franken, und schwanken um {}. ",
        "In this calculation bonds bring {} per year, about what good bonds in francs yield at the moment, and go up and down by {}. ",
        format_percent(BOND_RETURN),
        format_whole_percent(BOND_VOLATILITY)
    )
}

/// «Umschichten vor der Pensionierung»: what moving to bonds costs if all goes well, what it
/// saves in a crash at the end, and how often the money lasts.
fn shift_card(plan: &FinancialPlan, active: RwSignal<usize>) -> Option<AnyView> {
    let periods = shift_periods(plan);
    let last_period = *periods.last()?;
    let options: Vec<String> = periods.iter().map(|years| trf!("{years} Jahre", "{years} years")).collect();
    let switch = (periods.len() > 1)
        .then(|| view! { <Switch label=tr("Über wie viele Jahre", "Over how many years") options active on_choose=move |i| active.set(i) /> });
    let title = tr("Umschichten vor der Pensionierung", "Moving to safety before retirement");
    let assumed = assumed();
    let until_age = plan.assumptions.plan_until_age();
    let plan = plan.clone();
    let content = move || {
        let years = periods.get(active.get()).copied().unwrap_or(last_period);
        let outcome = |share| run_shift(&plan, Shift { share, years }, today());
        let unchanged = outcome(0.0);
        let rows = BOND_SHARES
            .into_iter()
            .enumerate()
            .map(|(i, share)| {
                let outcome = outcome(share);
                let lasts =
                    chance_of_shift(&plan, Shift { share, years }, today()).map(|l| format_whole_percent(l.lasts));
                view! {
                    <tr>
                        <td>{bonds_name(share)}</td>
                        {shift_cell(outcome.usual, unchanged.usual, i == 0)}
                        {shift_cell(outcome.crash, unchanged.crash, i == 0)}
                        <td class="num"><strong>{lasts}</strong></td>
                    </tr>
                }
            })
            .collect_view();
        let first = plan.assumptions.retirement_year() - years;
        view! {
            <p class="muted">
                {if years == 1 { trf!("Du verschiebst {first} einen Teil", "In {first} you move part of") } else { trf!("Du verschiebst ab {first} jedes Jahr einen Teil", "Every year from {first} you move part of") }}
                {tr(" deiner Aktienfonds und anderen schwankenden Anlagen in Anleihen und lässt es danach so. Was bringt das?", " your stock funds and other volatile investments into bonds and leave it that way. What does that bring?")}
            </p>
            <div class="table-scroll">
                <table class="table shift-table">
                    <thead>
                        <tr>
                            <th>{tr("Am Schluss", "At the end")}</th>
                            <th class="num">{tr("Ohne Crash", "Without a crash")}</th>
                            <th class="num">{tr("Mit Crash", "With a crash")}</th>
                            <th class="num">{trf!("Reicht bis {until_age}", "Lasts until {until_age}")}</th>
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
                <h2>{title} <Info about=title>
                    {tr("Ohne und mit Crash: wie viel deines Bedarfs gedeckt ist, darunter der Unterschied pro Monat zu «Nichts», in heutiger ", "Without and with a crash: how much of what you need is covered, below it the difference per month to “Nothing”, in today's ")}
                    {tr("Kaufkraft. Der Crash kommt im letzten Jahr vor der Pensionierung, Anleihen verlieren dann ", "purchasing power. The crash comes in the last year before retirement, bonds then lose ")} {format_loss(BOND_CRASH_LOSS)}
                    {tr(". «Reicht bis»: in wie vielen Börsenverläufen das Geld so lange reicht, wie unter «Risiko». ", ". “Lasts until”: in how many courses of the markets the money lasts that long, as under “Risk”. ")}
                    {assumed} {tr("Steuern auf Erträge und die Kosten des Umschichtens sind nicht dabei.", "Taxes on income from it and the costs of moving are not included.")}
                </Info></h2>
                {switch}
            </div>
            {content}
        </section>
    }.into_any())
}

/// In retirement: how to divide the money between stock funds and bonds from now on.
fn mix_card(plan: &FinancialPlan) -> Option<AnyView> {
    if !can_shift(plan) {
        return None;
    }
    let chances: Vec<(f64, Likelihood)> = BOND_SHARES
        .into_iter()
        .filter_map(|share| Some((share, chance_of_shift(plan, Shift { share, years: 0 }, today())?)))
        .collect();
    let (_, unchanged) = chances.first()?;
    let (until_age, first_age) = (unchanged.until_age, unchanged.by_age.first()?.0);
    // Bonds help early and cost later, so an age on the way is shown, too.
    let on_the_way = Some(until_age - 10).filter(|age| *age >= first_age + 5);
    let assumed = assumed();
    let title = tr("Aktienfonds und Anleihen", "Stock funds and bonds");
    let rows = chances
        .iter()
        .map(|(share, likely)| {
            let at = on_the_way.map(|age| {
                let lasts =
                    likely.by_age.iter().find(|(a, _)| *a == age).map(|(_, lasts)| format_whole_percent(*lasts));
                view! { <td class="num"><strong>{lasts}</strong></td> }
            });
            let careful = ((likely.careful_monthly - likely.pensions_monthly).max(0.0) / 10.0).floor() * 10.0;
            view! {
                <tr>
                    <td>{if *share == 0.0 { tr("Wie heute", "As it is today").into() } else { bonds_name(*share) }}</td>
                    {at}
                    <td class="num"><strong>{format_whole_percent(likely.lasts)}</strong></td>
                    <td class="num">{format_chf(careful)}</td>
                </tr>
            }
        })
        .collect_view();
    Some(view! {
        <section class="card">
            <h2>{title} <Info about=title>
                {tr("Prozent: in wie vielen Börsenverläufen dein Geld so lange reicht, wie unter «Risiko». «Vorsichtig»: so viel könntest du pro Monat ", "Percentages: in how many courses of the markets your money lasts that long, as under “Risk”. “Careful”: this much you could withdraw per month ")}
                {tr("entnehmen, damit es in 85% der Verläufe reicht. Die Aufteilung bleibt jedes Jahr gleich. ", "so that it lasts in 85% of the courses. The division stays the same every year. ")}
                {assumed} {tr("Der Notgroschen bleibt. Steuern auf Erträge und die Kosten des Umschichtens sind nicht dabei. Das ist keine Anlageempfehlung.", "The emergency fund stays. Taxes on income from it and the costs of moving are not included. This is not investment advice.")}
            </Info></h2>
            <p class="muted">
                {tr("Was, wenn du ab jetzt einen Teil deiner schwankenden Anlagen in Anleihen hältst? Anleihen schützen vor schlechten ", "What if you keep part of your volatile investments in bonds from now on? Bonds protect from bad ")}
                {tr("Börsenjahren am Anfang, bringen aber über die Jahre weniger.", "years in the markets at the start, but bring less over the years.")}
            </p>
            <div class="table-scroll">
                <table class="table shift-table">
                    <thead>
                        <tr>
                            <th></th>
                            {on_the_way.map(|age| view! { <th class="num">{trf!("Reicht bis {age}", "Lasts until {age}")}</th> })}
                            <th class="num">{trf!("Reicht bis {until_age}", "Lasts until {until_age}")}</th>
                            <th class="num">{tr("Vorsichtig pro Monat", "Careful per month")}</th>
                        </tr>
                    </thead>
                    <tbody>{rows}</tbody>
                </table>
            </div>
        </section>
    }.into_any())
}

/// Whether there is a need and money to live off: without them there is nothing to compare.
fn is_comparable(evaluation: &PlanEvaluation) -> bool {
    match &evaluation.drawdown {
        Some(d) => d.need_monthly > 0.0 && d.available > 0.0,
        None => {
            evaluation.summary.pension.required_monthly > 0.0 && evaluation.summary.wealth.at_retirement_nominal > 0.0
        }
    }
}

/// «Womit gerechnet wird», below the scenarios and the events.
#[component]
fn AssumptionsButton(plan: FinancialPlan, shown: RwSignal<bool>) -> impl IntoView {
    let retired = plan.assumptions.is_retired();
    let assets = StoredValue::new(plan.assets);
    view! {
        <button type="button" class="button scenarios__assumptions" on:click=move |_| shown.set(true)>
            {tr("Womit gerechnet wird", "How it is calculated")}
        </button>
        <Show when=move || shown.get()>
            <AssumptionsDialog assets retired on_close=move |()| shown.set(false) />
        </Show>
    }
}

/// Under «Risiko»: crypto and single stocks compared with a world ETF, for those who have some.
#[component]
pub fn FundCards(#[prop(into)] evaluated: Signal<(FinancialPlan, PlanEvaluation)>) -> impl IntoView {
    move || {
        evaluated.with(|(plan, evaluation)| {
            is_comparable(evaluation).then(|| COMPARED.map(|kind| fund_card(plan, kind)).into_iter().collect_view())
        })
    }
}

/// On the overview: the cases, and moving into bonds before or in retirement.
#[component]
pub fn ScenariosCard(#[prop(into)] evaluated: Signal<(FinancialPlan, PlanEvaluation)>) -> impl IntoView {
    // Outside the content, so the choices stay when the figures change.
    let show_assumptions = RwSignal::new(false);
    let shift_period = RwSignal::new(0);
    move || {
        evaluated.with(|(plan, evaluation)| {
            is_comparable(evaluation).then(|| view! {
                <section class="card">
                    <h2>{tr("Szenarien", "Scenarios")} <Info about=tr("Szenarien", "Scenarios")>
                        {tr("Was, wenn deine Anlagen über all die Jahre schlechter oder besser laufen als erwartet? Und was, wenn du gar nicht anlegst? ", "What if your investments do worse or better than expected over all these years? And what if you do not invest at all? ")}
                        {tr("Beträge in heutiger Kaufkraft. Das sind Beispiele, keine Vorhersagen.", "Amounts in today's purchasing power. These are examples, not predictions.")}
                    </Info></h2>
                    {case_list(plan)}
                    <AssumptionsButton plan=plan.clone() shown=show_assumptions />
                </section>
                {if plan.assumptions.is_retired() { mix_card(plan) } else { shift_card(plan, shift_period) }}
            })
        })
    }
}

/// Under «Risiko»: single events going wrong.
#[component]
pub fn EventsCard(#[prop(into)] evaluated: Signal<(FinancialPlan, PlanEvaluation)>) -> impl IntoView {
    // Outside the content, so the choices stay when the figures change.
    let shock_year = RwSignal::new(None::<i32>);
    let case = RwSignal::new(1);
    let show_assumptions = RwSignal::new(false);
    move || {
        evaluated.with(|(plan, evaluation)| {
            if !is_comparable(evaluation) {
                return None;
            }
            let (when, events) = if evaluation.drawdown.is_some() {
                (tr(" Verluste kommen gleich im nächsten Jahr.", " Losses come right next year."), events_retired(plan, case).into_any())
            } else {
                let when = if shock_years(plan).len() > 1 { "" } else { tr(" Verluste kommen im letzten Jahr vor der Pensionierung.", " Losses come in the last year before retirement.") };
                (when, events_by_year(plan, shock_year, case).into_any())
            };
            let signs = signs_explained(evaluation.drawdown.is_some());
            let cases = Scenario::EVENT_CASES.map(|s| name(s).trim_end_matches(tr(" Case", " case")).to_owned()).to_vec();
            Some(view! {
                <section class="card">
                    <div class="card__head">
                        <h2>
                            {tr("Einzelereignisse", "Single events")}
                            <Info about=tr("Einzelereignisse", "Single events")>{signs}</Info>
                        </h2>
                        <Switch label=tr("Szenario der Einzelereignisse", "Scenario of the single events") options=cases active=case on_choose=move |i| case.set(i) />
                    </div>
                    <p class="muted">{tr("Eine einzelne Sache geht schief. Oben rechts wählst du, wie es sonst läuft.", "One single thing goes wrong. At the top right you choose how things go otherwise.")} {when}</p>
                    {events}
                    <AssumptionsButton plan=plan.clone() shown=show_assumptions />
                </section>
            })
        })
    }
}

/// What ✓ and ! mean in the list, and how that differs from the share of the courses.
fn signs_explained(retired: bool) -> String {
    let signs = if retired {
        tr(
            "✓ heisst: Das Geld reicht bis zum geplanten Alter. ! heisst: Es geht vorher aus. ",
            "✓ means: the money lasts until the planned age. ! means: it runs out before. ",
        )
    } else {
        tr(
            "✓ heisst: Dein Bedarf im Alter ist gedeckt. ! heisst: Es fehlt etwas. ",
            "✓ means: what you need in retirement is covered. ! means: something is missing. ",
        )
    };
    let steady = tr(
        "Dafür rechnet die App jedes Jahr mit derselben Rendite, abgesehen vom Ereignis. «Reicht in … der Verläufe» rechnet mit guten und schlechten Börsenjahren und ist strenger. Darum kann ein ✓ dort stehen, obwohl es oben «Knapp» heisst.",
        "For this the app assumes the same return every year, apart from the event. “Lasts in … of the courses” takes good and bad years in the markets and is stricter. That is why there can be a ✓ even though it says “Tight” above.",
    );
    format!("{signs}{steady}")
}

/// The loss in a crash next to the usual ups and downs: for crypto the two are close enough to
/// look like a mistake.
fn crash_explained(assets: &[Asset]) -> Option<String> {
    let usual: Vec<String> = Risk::ALL
        .into_iter()
        .filter(|risk| risk.volatility() > 0.0 && assets.iter().any(|a| a.risk() == *risk))
        .map(|risk| format!("{} {}", risk.label(), format_whole_percent(risk.volatility())))
        .collect();
    (!usual.is_empty()).then(|| {
        trf!(
            "«Crash» ist der Verlust in einem einzigen, sehr schlechten Jahr. Die übliche Schwankung pro Jahr ist etwas anderes, mit ihr rechnen die Börsenverläufe unter «Risiko»: {}.",
            "“Crash” is the loss in one single, very bad year. The usual ups and downs per year are something else; the courses of the markets under “Risk” use them: {}.",
            usual.join(", ")
        )
    })
}

/// The returns and losses behind the scenarios: for looking up, so not on the page itself.
#[component]
fn AssumptionsDialog(
    assets: StoredValue<Vec<Asset>>,
    retired: bool,
    #[prop(into)] on_close: Callback<()>,
) -> impl IntoView {
    let crypto = assets.with_value(|assets| assets.iter().any(|a| a.risk() == Risk::Crypto));
    view! {
        <Modal label=tr("Womit gerechnet wird", "How it is calculated") on_close>
            <div class="close-year stack">
                <h2>{tr("Womit gerechnet wird", "How it is calculated")}</h2>
                {assets.with_value(|assets| assumptions_table(assets))}
                {assets.with_value(|assets| crash_explained(assets)).map(|text| view! { <p class="muted">{text}</p> })}
                <p class="muted">
                    {tr("Bei «Nur sparen» liegt alles, was du frei angelegt hast, auf einem Konto mit dem Zins deines Notgroschens. ", "With “Saving only”, everything you have invested freely is in an account with the interest of your emergency fund. ")}
                    {tr("Die Säule 3a bleibt, bringt aber nur denselben Zins. ", "The pillar 3a stays, but only brings the same interest. ")}
                    {tr("Kosten sind bei allen Renditen schon abgezogen. Je stärker eine Anlage schwankt, desto weiter liegen Bear und Bull Case auseinander. Rendite und ", "Costs are deducted from all returns already. The more an investment goes up and down, the further apart are the bear and bull case. You change the return and ")}
                    {tr("Einstufung änderst du unter «Plan».", "the type under “Plan”.")}
                </p>
                {if retired {
                    view! {
                        <p class="muted">{tr("Nach dem Crash gilt wieder deine Rendite, ohne dass der Verlust aufgeholt wird.", "After the crash your return applies again, without making up for the loss.")}</p>
                    }.into_any()
                } else {
                    view! {
                        <p class="muted">
                            {tr("Nach einem Crash sind Aktien und gemischte Anlagen nach ", "After a crash, stocks and mixed investments are back at the level before it within ")} {RECOVERY_YEARS} {tr(" Jahren wieder auf dem Stand ", " years; ")}
                            {tr("davor, danach gilt wieder deine Rendite. Das ist eine Annahme: Es kann auch länger dauern. ", "after that your return applies again. This is an assumption: it can also take longer. ")}
                            {tr("Einzelne Aktien und Krypto erholen sich in dieser Rechnung nicht.", "In this calculation single stocks and crypto do not recover.")}
                        </p>
                        {crypto.then(|| view! {
                            <p class="muted">
                                {tr("Ist Krypto auf null, fliesst die Sparrate dafür in einen Welt-ETF. Dafür rechnet die App mit ", "Once crypto is at zero, the savings for it go into a world ETF. For this the app assumes ")}
                                {format_percent(WORLD_ETF_RETURN)} {tr(" pro Jahr, im Bear und Bull Case mit 2 Prozentpunkten weniger oder mehr. Auch das ist eine Annahme.", " per year, and 2 percentage points less or more in the bear and bull case. This is an assumption, too.")}
                            </p>
                        })}
                    }.into_any()
                }}
                <div class="modal__actions">
                    <button type="button" class="button button--primary" on:click=move |_| on_close.run(())>{tr("Schliessen", "Close")}</button>
                </div>
            </div>
        </Modal>
    }
}
