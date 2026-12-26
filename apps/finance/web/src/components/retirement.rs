//! The views of a plan in retirement: whether the wealth grows, stays or shrinks with
//! what is taken from it, and the years ahead. Also the notice when working life ends.

use finanzapp_core::math::safe_divide;
use finanzapp_core::{Asset, Drawdown, OLDEST_AGE, RowKind, Trend, retire, retirement_reached};
use leptos::prelude::*;

use super::info::Info;
use super::overview::{StatusIcon, mix_bar, payout_tax_line};
use super::wealth_chart::asset_color;
use crate::browser::{format_amount, format_chf, format_percent, format_whole_percent, today};
use crate::draft::PlanDraft;

/// What becomes of the wealth, and if it shrinks, until when it lasts.
fn verdict(d: &Drawdown) -> String {
    if d.lives_on_pensions() {
        return "Du lebst ganz von deinen Renten".to_owned();
    }
    if d.available <= 0.0 {
        return "Es ist kein Vermögen da, aus dem du etwas nehmen kannst".to_owned();
    }
    match (d.trend, d.lasts_until, d.lasts_until_age) {
        (Trend::Grows, ..) => "Dein Vermögen wächst".to_owned(),
        (Trend::Stays, ..) => "Dein Vermögen bleibt etwa gleich".to_owned(),
        (Trend::Shrinks, Some(year), Some(age)) => {
            format!("Dein Vermögen schrumpft und reicht bis Alter {age} (Jahr {year})")
        }
        (Trend::Shrinks, ..) => format!("Dein Vermögen schrumpft, reicht aber über Alter {OLDEST_AGE} hinaus"),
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
            format!("{difference} weniger als jetzt")
        } else {
            format!("{difference} mehr als jetzt")
        }
    };
    let line = move |goal: String, amount: f64| {
        view! { <li>{goal} ": höchstens " <strong>{format_chf(amount)} " pro Monat"</strong> " entnehmen, " {compared(amount)}</li> }
    };
    let keeping = match d.keeping_withdrawal {
        _ if d.trend == Trend::Stays => None,
        Some(amount) => Some(line("Damit dein Vermögen erhalten bleibt".to_owned(), amount).into_any()),
        None => Some(
            view! { <li>"Auch ohne Entnahme verliert dein Vermögen an Kaufkraft: Es bringt weniger ein, als die Preise steigen."</li> }
                .into_any(),
        ),
    };
    let lasting =
        d.runs_out.is_some().then(|| line(format!("Damit es bis Alter {} reicht", d.until_age), d.max_withdrawal()));
    (d.available > 0.0 && (keeping.is_some() || lasting.is_some())).then(|| {
        view! { <div class="pension__next"><ul>{lasting} {keeping}</ul></div> }
    })
}

/// What one lives on, and what that does to the wealth: does it grow, stay or shrink?
#[component]
pub fn DrawdownStatus(drawdown: Drawdown, wealth: f64) -> impl IntoView {
    let d = drawdown;
    let reserve = d.reserve(wealth);
    let tax = payout_tax_line(d.payout_tax, true);
    let need = d.need_monthly;
    if need <= 0.0 {
        return view! {
            <section class="card pension" aria-label="Ruhestand">
                <h2 class="pension__title">"Noch keine Aussage zum Ruhestand"</h2>
                <p class="pension__sub">
                    "Trag unter «Plan» deine Renten ein und wie viel du pro Monat aus dem Vermögen nimmst. "
                    "Dann siehst du, ob dein Vermögen wächst oder schrumpft."
                </p>
            </section>
        }
        .into_any();
    }
    let fine = is_fine(&d);
    let next = advice(&d);
    let has_wealth = d.available > 0.0;
    let percent = (d.change() * 100.0).round();
    let change = if percent < 0.0 { format!("−{:.0}%", -percent) } else { format!("+{percent:.0}%") };
    view! {
        <section class=if fine { "card pension pension--good" } else { "card pension pension--gap" } aria-label="Ruhestand">
            <div class="pension__head">
                <span class="pension__icon" aria-hidden="true">{if fine { "✓" } else { "!" }}</span>
                <div class="pension__text">
                    <h2 class="pension__title">{verdict(&d)}</h2>
                    <p class="pension__sub">
                        "Du lebst von " <strong>{format_chf(need)}</strong> " pro Monat."
                        {has_wealth.then(|| view! {
                            " Aus " {format_chf(d.available)} " Vermögen heute werden bis Alter " {d.until_age} " "
                            <strong>{format_chf(d.available_at_end)}</strong> ", in heutiger Kaufkraft."
                        })}
                    </p>
                </div>
                {has_wealth.then(|| view! {
                    <p class="pension__coverage">
                        <span class="pension__coverage-value">{change}</span>
                        <span class="pension__coverage-label">"bis Alter " {d.until_age}</span>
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
                    "AHV + PK " <strong>{format_chf(d.pensions_monthly)}</strong>
                    <Info about="AHV + PK">
                        "Die 13. AHV-Rente ist auf die Monate verteilt. Die AHV steigt mit der Inflation. Die PK-Rente bleibt "
                        "gleich hoch und verliert jedes Jahr an Kaufkraft"
                        {if d.withdrawal_stays_same { ". " } else { "; das gleicht die Entnahme aus. " }}
                        "Einkommens- und Vermögenssteuern sind nicht eingerechnet."
                    </Info>
                </li>
                <li>
                    <span class="legend__swatch coverage__part--own"></span>
                    "aus dem Vermögen " <strong>{format_chf(d.withdrawal_monthly)}</strong>
                    {(d.withdrawal_monthly > 0.0).then(|| view! {
                        <span class="pension__share">
                            {if d.withdrawal_stays_same { "bleibt gleich" } else { "steigt mit der Inflation" }}
                        </span>
                    })}
                </li>
            </ul>
            {d.ahv_to_come.map(|(year, monthly)| view! {
                <p class="muted pension__detail">
                    "Ab " {year} " kommt die AHV mit " <strong>{format_chf(monthly)}</strong> " pro Monat dazu"
                    {if d.withdrawal_stays_same { "." } else { ". Dann nimmst du entsprechend weniger aus dem Vermögen." }}
                </p>
            })}
            {tax}
            {(reserve > 0.5).then(|| view! {
                <p class="muted pension__detail">
                    "Deine Liquidität von " {format_chf(reserve)} " bleibt als Reserve stehen und ist nicht eingerechnet."
                </p>
            })}
            {next}
        </section>
    }
    .into_any()
}

/// One line for the inputs tab, so every change shows at once what it does to the wealth.
#[component]
pub fn DrawdownBadge(drawdown: Drawdown) -> impl IntoView {
    if drawdown.need_monthly <= 0.0 {
        return view! {
            <p class="pension-badge" role="status">
                <span>"Trag deine Renten und die Entnahme ein, dann zeigt sich, ob dein Vermögen wächst oder schrumpft."</span>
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
            "Vermögen heute".to_owned(),
            format_chf(wealth),
            format!("davon {} zum Leben eingerechnet", format_chf(d.available)),
        ),
        (
            "Entnahme pro Monat".to_owned(),
            format_chf(d.withdrawal_monthly),
            if d.available > 0.0 {
                format!("{} pro Jahr, {} des Vermögens", format_chf(yearly), format_percent(yearly / d.available))
            } else {
                "was die Renten nicht decken".to_owned()
            },
        ),
        (
            format!("Vermögen mit {}", d.until_age),
            format_chf(d.rows.last().map_or(0.0, |r| r.total_real)),
            match halfway {
                _ if d.runs_out.is_some() && d.reserve(wealth) > 0.5 => {
                    "in heutiger Kaufkraft, nur noch die Reserve".to_owned()
                }
                Some(value) => format!("in heutiger Kaufkraft · mit 85: {}", format_chf(value)),
                None => "in heutiger Kaufkraft".to_owned(),
            },
        ),
    ];
    view! {
        <section class="kpis" aria-label="Kennzahlen">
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
    let bar = (total > 0.0).then(|| view! { <div class="mixes">{mix_bar("Heute".to_owned(), parts)}</div> });
    let rows = rows
        .iter()
        .map(|asset| {
            let color = asset_color(&assets, &asset.id);
            let category = asset.category.label();
            let name = asset.name.clone();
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
                    <td class="num">{format_percent(asset.expected_return)}</td>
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
                            <th>"Anlage"</th>
                            <th class="num">"Heute"</th>
                            <th class="num">"Rendite p.a."</th>
                        </tr>
                    </thead>
                    <tbody>{rows}</tbody>
                    <tfoot>
                        <tr>
                            <td>"Total"</td>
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
                        {shortfall.map(|s| view! { <span class="cell-detail negative">"es fehlen " {format_amount(s)}</span> })}
                    </td>
                    <td class="num strong">{format_amount(row.total)}</td>
                    <td class="num">{if kind == RowKind::Actual { "–".to_owned() } else { format_amount(row.total_real) }}</td>
                </tr>
            }
        })
        .collect_view();
    view! {
        <p class="muted">
            "Beträge in CHF pro Jahr, in Franken des jeweiligen Jahres. Was die Renten nicht decken, kommt zu Beginn des "
            "Jahres anteilig aus deinen Anlagen. Renten über dem Bedarf gelten als ausgegeben. Vom laufenden Jahr zählen "
            "nur die Monate, die noch kommen. «real» ist das Vermögen in heutiger Kaufkraft."
        </p>
        <div class="table-scroll">
            <table class="table projection-table">
                <thead>
                    <tr class="table__groups">
                        <th class="sticky-col"></th>
                        <th class="group"></th>
                        <th colspan="3" class="group">"Im Jahr"</th>
                        <th colspan="2" class="group">"Vermögen Ende Jahr"</th>
                    </tr>
                    <tr>
                        <th class="sticky-col">"Jahr"</th>
                        <th class="num group-end">"Alter"</th>
                        <th class="num">"Bedarf"</th>
                        <th class="num">"AHV + PK"</th>
                        <th class="num group-end">"Entnahme"</th>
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
                    <h2>"Zeit für den Ruhestand"</h2>
                    <p>
                        "Dein Pensionierungsjahr " {year} " ist erreicht. Stell den Plan um: Dann siehst du, ob dein Vermögen "
                        "wächst oder schrumpft und wie viel du daraus nehmen kannst. Anlagen und Historie bleiben erhalten; "
                        "Renten und Entnahme übernimmt die App als Vorschlag."
                    </p>
                    <p class="muted">"Arbeitest du noch? Dann trag unter «Plan» → «Annahmen» ein späteres Pensionierungsjahr ein."</p>
                    <div class="button-row">
                        <button type="button" class="button button--primary" on:click=move |_| switch_to_retirement(plan)>
                            "Auf Ruhestand umstellen"
                        </button>
                    </div>
                </section>
            }
        })
    }
}
