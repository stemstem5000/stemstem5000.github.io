//! The views of a plan in retirement: whether the wealth grows, stays or shrinks with
//! what is taken from it, and the years ahead. Also the notice when working life ends.

use finanzapp_core::math::safe_divide;
use finanzapp_core::shown_name;
use finanzapp_core::{Asset, Drawdown, OLDEST_AGE, RowKind, Trend, retire, retirement_reached};
use leptos::prelude::*;
use spaces_core::lang::tr;
use spaces_core::trf;

use super::info::Info;
use super::overview::{StatusIcon, mix_bar, payout_tax_line};
use super::wealth_chart::asset_color;
use crate::browser::{format_amount, format_chf, format_percent, format_whole_percent, today};
use crate::draft::PlanDraft;

/// What becomes of the wealth, and if it shrinks, until when it lasts.
fn verdict(d: &Drawdown) -> String {
    if d.lives_on_pensions() {
        return tr("Du lebst ganz von deinen Renten", "You live entirely on your pensions").to_owned();
    }
    if d.available <= 0.0 {
        return tr(
            "Es ist kein Vermögen da, aus dem du etwas nehmen kannst",
            "There is no wealth you could take anything from",
        )
        .to_owned();
    }
    match (d.trend, d.lasts_until, d.lasts_until_age) {
        (Trend::Grows, ..) => tr("Dein Vermögen wächst", "Your wealth is growing").to_owned(),
        (Trend::Stays, ..) => tr("Dein Vermögen bleibt etwa gleich", "Your wealth stays about the same").to_owned(),
        (Trend::Shrinks, Some(year), Some(age)) => {
            trf!(
                "Dein Vermögen schrumpft und reicht bis Alter {age} (Jahr {year})",
                "Your wealth is shrinking and lasts until age {age} (year {year})"
            )
        }
        (Trend::Shrinks, ..) => trf!(
            "Dein Vermögen schrumpft, reicht aber über Alter {OLDEST_AGE} hinaus",
            "Your wealth is shrinking but lasts beyond age {OLDEST_AGE}"
        ),
    }
}

/// Whether nothing needs to change: the money lasts at least until the planned age.
fn is_fine(d: &Drawdown) -> bool {
    d.runs_out.is_none() || d.lives_on_pensions()
}

/// What could be taken instead: so that the wealth stays, and so that it lasts if it does not.
fn advice(d: &Drawdown) -> impl IntoView + use<> {
    let planned = d.withdrawal_monthly;
    let compared = move |amount: f64| {
        let difference = format_chf((amount - planned).abs());
        if amount < planned {
            trf!("{difference} weniger als jetzt", "{difference} less than now")
        } else {
            trf!("{difference} mehr als jetzt", "{difference} more than now")
        }
    };
    let line = move |goal: String, amount: f64| {
        view! { <li>{goal} {tr(": höchstens ", ": withdraw at most ")} <strong>{format_chf(amount)} {tr(" pro Monat", " per month")}</strong> {tr(" entnehmen, ", ", ")} {compared(amount)}</li> }
    };
    let keeping = match d.keeping_withdrawal {
        _ if d.trend == Trend::Stays => None,
        Some(amount) => Some(line(tr("Damit dein Vermögen erhalten bleibt", "To keep your wealth").to_owned(), amount).into_any()),
        None => Some(
            view! { <li>{tr("Auch ohne Entnahme verliert dein Vermögen an Kaufkraft: Es bringt weniger ein, als die Preise steigen.", "Even without withdrawals your wealth loses purchasing power: it brings in less than prices rise.")}</li> }
                .into_any(),
        ),
    };
    let lasting = d.runs_out.is_some().then(|| {
        line(trf!("Damit es bis Alter {} reicht", "To make it last until age {}", d.until_age), d.max_withdrawal())
    });
    (d.available > 0.0 && (keeping.is_some() || lasting.is_some())).then(|| {
        view! { <div class="pension__next"><ul>{lasting} {keeping}</ul></div> }
    })
}

/// The frame of the card with [`drawdown_status`]: green or red, or plain without a need.
pub fn drawdown_class(d: &Drawdown) -> &'static str {
    match d {
        d if d.need_monthly <= 0.0 => "card pension",
        d if is_fine(d) => "card pension pension--good",
        _ => "card pension pension--gap",
    }
}

/// [`drawdown_status`] as a card of its own.
#[component]
pub fn DrawdownStatus(drawdown: Drawdown, wealth: f64) -> impl IntoView {
    let class = drawdown_class(&drawdown);
    view! {
        <section class=class aria-label=tr("Ruhestand", "Retirement")>{drawdown_status(drawdown, wealth)}</section>
    }
}

/// What one lives on, and what that does to the wealth: does it grow, stay or shrink?
pub fn drawdown_status(drawdown: Drawdown, wealth: f64) -> AnyView {
    let d = drawdown;
    let reserve = d.reserve(wealth);
    let tax = payout_tax_line(d.payout_tax, None);
    let need = d.need_monthly;
    if need <= 0.0 {
        return view! {
                <h2 class="pension__title">{tr("Noch keine Aussage zum Ruhestand", "Nothing to say about your retirement yet")}</h2>
                <p class="pension__sub">
                    {tr("Trag unter «Plan» deine Renten ein und wie viel du pro Monat aus dem Vermögen nimmst. ", "Under “Plan”, enter your pensions and how much you take from your wealth per month. ")}
                    {tr("Dann siehst du, ob dein Vermögen wächst oder schrumpft.", "Then you see whether your wealth is growing or shrinking.")}
                </p>
        }
        .into_any();
    }
    let fine = is_fine(&d);
    let next = advice(&d);
    let has_wealth = d.available > 0.0;
    let percent = (d.change() * 100.0).round();
    let change = if percent < 0.0 { format!("−{:.0}%", -percent) } else { format!("+{percent:.0}%") };
    view! {
            <div class="pension__head">
                <span class="pension__icon" aria-hidden="true">{if fine { "✓" } else { "!" }}</span>
                <div class="pension__text">
                    <h2 class="pension__title">{verdict(&d)}</h2>
                    <p class="pension__sub">
                        {tr("Du lebst von ", "You live on ")} <strong>{format_chf(need)}</strong> {tr(" pro Monat.", " per month.")}
                        {has_wealth.then(|| view! {
                            {tr(" Aus ", " Your wealth: ")} {format_chf(d.available)} {tr(" Vermögen heute werden bis Alter ", " today, and at age ")} {d.until_age} " "
                            <strong>{format_chf(d.available_at_end)}</strong> {tr(", in heutiger Kaufkraft.", ", in today's purchasing power.")}
                        })}
                    </p>
                </div>
                {has_wealth.then(|| view! {
                    <p class="pension__coverage">
                        <span class="pension__coverage-value">{change}</span>
                        <span class="pension__coverage-label">{tr("bis Alter ", "until age ")} {d.until_age}</span>
                    </p>
                })}
            </div>
            <div class="coverage__track" aria-hidden="true">
                <span class="coverage__part coverage__part--state" style:width=format!("{:.2}%", d.pensions_monthly / need * 100.0)></span>
                <span class="coverage__part coverage__part--own" style:width=format!("{:.2}%", d.withdrawal_monthly / need * 100.0)></span>
            </div>
            <ul class="legend pension__legend">
                <li>
                    <span class="legend__swatch coverage__part--state"></span>
                    {tr("AHV + PK ", "AHV + PK ")} <strong>{format_chf(d.pensions_monthly)}</strong>
                    <Info about=tr("AHV + PK", "AHV + PK")>
                        {tr("Die 13. AHV-Rente ist auf die Monate verteilt. Die AHV steigt mit der Inflation. Die PK-Rente bleibt ", "AHV is the state pension, PK the pension fund (Pensionskasse). The 13th AHV pension is spread over the months. The AHV rises with inflation. The pension from the pension fund ")}
                        {tr("gleich hoch und verliert jedes Jahr an Kaufkraft", "stays the same and loses purchasing power every year")}
                        {if d.withdrawal_stays_same { ". " } else { tr("; das gleicht die Entnahme aus. ", "; the withdrawal makes up for that. ") }}
                        {tr("Einkommens- und Vermögenssteuern sind nicht eingerechnet.", "Income and wealth taxes are not included.")}
                    </Info>
                </li>
                <li>
                    <span class="legend__swatch coverage__part--own"></span>
                    {tr("aus dem Vermögen ", "from your wealth ")} <strong>{format_chf(d.withdrawal_monthly)}</strong>
                    {(d.withdrawal_monthly > 0.0).then(|| view! {
                        <span class="pension__share">
                            {if d.withdrawal_stays_same { tr("bleibt gleich", "stays the same") } else { tr("steigt mit der Inflation", "rises with inflation") }}
                        </span>
                    })}
                </li>
            </ul>
            {d.ahv_to_come.map(|(year, monthly)| view! {
                <p class="muted pension__detail">
                    {tr("Ab ", "From ")} {year} {tr(" kommt die AHV mit ", ", the AHV adds ")} <strong>{format_chf(monthly)}</strong> {tr(" pro Monat dazu", " per month")}
                    {if d.withdrawal_stays_same { "." } else { tr(". Dann nimmst du entsprechend weniger aus dem Vermögen.", ". You then take that much less from your wealth.") }}
                </p>
            })}
            {tax}
            {(reserve > 0.5).then(|| view! {
                <p class="muted pension__detail">
                    {tr("Deine Liquidität von ", "Your cash of ")} {format_chf(reserve)} {tr(" bleibt als Reserve stehen und ist nicht eingerechnet.", " stays as a reserve and is not included.")}
                </p>
            })}
            {next}
    }
    .into_any()
}

/// One line for the inputs tab, so every change shows at once what it does to the wealth.
#[component]
pub fn DrawdownBadge(drawdown: Drawdown) -> impl IntoView {
    if drawdown.need_monthly <= 0.0 {
        return view! {
            <p class="pension-badge" role="status">
                <span>{tr("Trag deine Renten und die Entnahme ein, dann zeigt sich, ob dein Vermögen wächst oder schrumpft.", "Enter your pensions and the withdrawal to see whether your wealth is growing or shrinking.")}</span>
            </p>
        }
        .into_any();
    }
    let fine = is_fine(&drawdown);
    view! {
        <p class=if fine { "pension-badge pension-badge--good" } else { "pension-badge pension-badge--gap" } role="status">
            <StatusIcon passed=fine />
            <span>{verdict(&drawdown)}</span>
        </p>
    }
    .into_any()
}

#[component]
pub fn DrawdownKpis(drawdown: Drawdown, wealth: f64) -> impl IntoView {
    let d = drawdown;
    let real_at = |age: i32| d.rows.iter().find(|r| r.age == age && r.flows.is_some()).map(|r| r.total_real);
    let halfway = real_at(85).filter(|_| d.until_age > 85);
    let yearly = d.withdrawal_monthly * 12.0;
    let tiles = [
        (
            tr("Vermögen heute", "Wealth today").to_owned(),
            format_chf(wealth),
            trf!("davon {} zum Leben eingerechnet", "of which {} counted for living", format_chf(d.available)),
        ),
        (
            tr("Entnahme pro Monat", "Withdrawal per month").to_owned(),
            format_chf(d.withdrawal_monthly),
            if d.available > 0.0 {
                trf!(
                    "{} pro Jahr, {} des Vermögens",
                    "{} per year, {} of your wealth",
                    format_chf(yearly),
                    format_percent(yearly / d.available)
                )
            } else {
                tr("was die Renten nicht decken", "what the pensions do not cover").to_owned()
            },
        ),
        (
            trf!("Vermögen mit {}", "Wealth at {}", d.until_age),
            format_chf(d.rows.last().map_or(0.0, |r| r.total_real)),
            match halfway {
                _ if d.runs_out.is_some() && d.reserve(wealth) > 0.5 => tr(
                    "in heutiger Kaufkraft, nur noch die Reserve",
                    "in today's purchasing power, only the reserve is left",
                )
                .to_owned(),
                Some(value) => trf!(
                    "in heutiger Kaufkraft · mit 85: {}",
                    "in today's purchasing power · at 85: {}",
                    format_chf(value)
                ),
                None => tr("in heutiger Kaufkraft", "in today's purchasing power").to_owned(),
            },
        ),
    ];
    view! {
        <section class="kpis" aria-label=tr("Kennzahlen", "Key figures")>
            {tiles.into_iter().map(|(label, value, detail)| view! {
                <article class="card kpi">
                    <h3 class="kpi__label">{label}</h3>
                    <p class="kpi__value">{value}</p>
                    <p class="kpi__detail">{detail}</p>
                </article>
            }).collect_view()}
        </section>
    }
}

/// The assets of a case (`rows`) today, with its returns; `assets` are those of the plan, for the colours. What is saved or reached by retirement no longer matters.
#[component]
pub fn RetiredAssetsTable(total: f64, rows: Vec<Asset>, assets: Vec<Asset>) -> impl IntoView {
    let share = move |asset: &Asset| safe_divide(asset.balance, total);
    let parts = rows.iter().map(|a| (asset_color(&assets, &a.id), share(a))).collect();
    let bar =
        (total > 0.0).then(|| view! { <div class="mixes">{mix_bar(tr("Heute", "Today").to_owned(), parts)}</div> });
    let rows = rows
        .iter()
        .map(|asset| {
            let color = asset_color(&assets, &asset.id);
            let category = asset.category.label();
            let name = shown_name(&asset.name).to_owned();
            view! {
                <tr>
                    <td>
                        <span class="asset-name">
                            <span class="legend__swatch" style:background=color></span>
                            <span>
                                {name.clone()}
                                {(name != category).then(|| view! { <span class="cell-detail">{category}</span> })}
                            </span>
                        </span>
                    </td>
                    <td class="num">
                        {format_amount(asset.balance)}
                        <span class="cell-detail">{format_whole_percent(share(asset))}</span>
                    </td>
                    <td class="num">{format_percent(asset.net_return())}</td>
                </tr>
            }
        })
        .collect_view();
    view! {
            {bar}
            <div class="table-scroll">
                <table class="table asset-table">
                    <thead>
                        <tr>
                            <th>{tr("Anlage", "Investment")}</th>
                            <th class="num">{tr("Heute", "Today")}</th>
                            <th class="num">{tr("Rendite p.a.", "Return per year")}</th>
                        </tr>
                    </thead>
                    <tbody>{rows}</tbody>
                    <tfoot>
                        <tr>
                            <td>{tr("Total", "Total")}</td>
                            <td class="num">{format_amount(total)}</td>
                            <td></td>
                        </tr>
                    </tfoot>
                </table>
            </div>
    }
}

/// Year by year: age, need, pensions, what is taken from the wealth and what is left.
#[component]
pub fn DrawdownTable(drawdown: Drawdown) -> impl IntoView {
    let rows = drawdown
        .rows
        .into_iter()
        .map(|row| {
            let kind = row.kind;
            let amount = |value: Option<f64>| value.map_or("–".to_owned(), format_amount);
            let shortfall = row.flows.map(|f| f.shortfall).filter(|s| *s > 0.0);
            view! {
                <tr class=format!("row--{}", kind.key())>
                    <td class="sticky-col">
                        {row.year}
                        {(kind != RowKind::Forecast).then(|| view! {
                            <span class=format!("tag tag--{}", kind.key())>{kind.label()}</span>
                        })}
                    </td>
                    <td class="num group-end">{row.age}</td>
                    <td class="num">{amount(row.flows.map(|f| f.need))}</td>
                    <td class="num">{amount(row.flows.map(|f| f.pensions))}</td>
                    <td class="num group-end">
                        {amount(row.flows.map(|f| f.withdrawal))}
                        {shortfall.map(|s| view! { <span class="cell-detail negative">{tr("es fehlen ", "missing ")} {format_amount(s)}</span> })}
                    </td>
                    <td class="num strong">{format_amount(row.total)}</td>
                    <td class="num">{if kind == RowKind::Actual { "–".to_owned() } else { format_amount(row.total_real) }}</td>
                </tr>
            }
        })
        .collect_view();
    view! {
        <p class="muted">
            {tr("Beträge in CHF pro Jahr, in Franken des jeweiligen Jahres. Was die Renten nicht decken, kommt zu Beginn des ", "Amounts in CHF per year, in francs of that year. What the pensions do not cover is taken from your investments at the start of the ")}
            {tr("Jahres anteilig aus deinen Anlagen. Renten über dem Bedarf gelten als ausgegeben. Vom laufenden Jahr zählen ", "year, from each in proportion. Pensions above what you need count as spent. Of the current year, only the months still to come ")}
            {tr("nur die Monate, die noch kommen. «real» ist das Vermögen in heutiger Kaufkraft.", "count. “real” is your wealth in today's purchasing power.")}
        </p>
        <div class="table-scroll">
            <table class="table projection-table">
                <thead>
                    <tr class="table__groups">
                        <th class="sticky-col"></th>
                        <th class="group"></th>
                        <th colspan="3" class="group">{tr("Im Jahr", "During the year")}</th>
                        <th colspan="2" class="group">{tr("Vermögen Ende Jahr", "Wealth at end of year")}</th>
                    </tr>
                    <tr>
                        <th class="sticky-col">{tr("Jahr", "Year")}</th>
                        <th class="num group-end">{tr("Alter", "Age")}</th>
                        <th class="num">{tr("Bedarf", "Needed")}</th>
                        <th class="num">{tr("AHV + PK", "AHV + PK")}</th>
                        <th class="num group-end">{tr("Entnahme", "Withdrawal")}</th>
                        <th class="num">"nominal"</th>
                        <th class="num">"real"</th>
                    </tr>
                </thead>
                <tbody>{rows}</tbody>
            </table>
        </div>
    }
}

/// Switches the draft to retirement and leads to the birth year if it is not known yet.
pub fn switch_to_retirement(plan: PlanDraft) {
    plan.draft.update(retire);
    if plan.draft.with_untracked(|p| p.assumptions.birth_year.is_none()) {
        plan.show_field.set(Some("assumptions.birthYear".to_owned()));
    }
}

/// Offers to switch once the retirement year is reached; until then such a plan is not valid.
#[component]
pub fn RetirementNotice(plan: PlanDraft) -> impl IntoView {
    let reached = Memo::new(move |_| plan.draft.with(|p| retirement_reached(p, today())));
    move || {
        reached.get().map(|year| {
            view! {
                <section class="card stack" role="status">
                    <h2>{tr("Zeit für den Ruhestand", "Time for retirement")}</h2>
                    <p>
                        {tr("Dein Pensionierungsjahr ", "You have reached your year of retirement, ")} {year} {tr(" ist erreicht. Stell den Plan um: Dann siehst du, ob dein Vermögen ", ". Switch the plan: then you see whether your wealth ")}
                        {tr("wächst oder schrumpft und wie viel du daraus nehmen kannst. Anlagen und Historie bleiben erhalten; ", "is growing or shrinking and how much you can take from it. Investments and history are kept; ")}
                        {tr("Renten und Entnahme übernimmt die App als Vorschlag.", "the app suggests the pensions and the withdrawal.")}
                    </p>
                    <p class="muted">{tr("Arbeitest du noch? Dann trag unter «Plan» → «Annahmen» ein späteres Pensionierungsjahr ein.", "Are you still working? Then enter a later year of retirement under “Plan” → “Assumptions”.")}</p>
                    <div class="button-row">
                        <button type="button" class="button button--primary" on:click=move |_| switch_to_retirement(plan)>
                            {tr("Auf Ruhestand umstellen", "Switch to retirement")}
                        </button>
                    </div>
                </section>
            }
        })
    }
}
