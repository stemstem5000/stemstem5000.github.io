//! The views of a plan in retirement: how long the money lasts, how much can be
//! spent, and the years ahead. Also the notice when working life ends.

use finanzapp_core::{Asset, Drawdown, PlanSummary, RowKind, retire, retirement_reached};
use leptos::prelude::*;

use super::info::{Info, More};
use super::overview::{StatusIcon, coverage_bar, mix_bar, need_share};
use super::wealth_chart::asset_color;
use crate::browser::{format_amount, format_chf, format_percent, format_whole_percent, today};
use crate::draft::PlanDraft;

/// «Dein Geld reicht bis Alter 95» or when it runs out, in a few words.
fn verdict(d: &Drawdown) -> String {
    match (d.runs_out, d.runs_out_age) {
        (Some(_), _) if d.available <= 0.0 => "Deine Renten decken den Bedarf nicht".to_owned(),
        (Some(year), Some(age)) => format!("Dein Geld geht im Jahr {year} aus (Alter {age})"),
        _ => format!("Dein Geld reicht bis Alter {}", d.until_age),
    }
}

/// The answer to «reicht es?»: until when, how much could be spent at most, and what
/// would help if it does not last.
#[component]
pub fn DrawdownStatus(drawdown: Drawdown, wealth: f64) -> impl IntoView {
    let d = drawdown;
    let reserve = wealth - d.available;
    let need = d.need_monthly;
    if need <= 0.0 {
        return view! {
            <section class="card pension" aria-label="Ruhestand">
                <h2 class="pension__title">"Noch keine Aussage zum Ruhestand"</h2>
                <p class="pension__sub">
                    "Trag unter «Eingaben» ein, wie viel du pro Monat zum Leben brauchst. "
                    "Dann siehst du, wie lange dein Geld reicht."
                </p>
            </section>
        }
        .into_any();
    }
    let lasts = d.runs_out.is_none();
    let own = (d.max_monthly - d.pensions_monthly).max(0.0);
    let difference = (d.max_monthly - need).abs();
    let until = d.until_age;
    let next = if lasts {
        view! {
            <p class="pension__next">
                "Du könntest bis zu " <strong>{format_chf(d.max_monthly)} " pro Monat"</strong> " ausgeben, "
                {format_chf(difference)} " mehr als geplant."
                {(d.available > 0.0).then(|| format!(" Dann wäre das Geld mit {until} aufgebraucht."))}
            </p>
        }
        .into_any()
    } else {
        view! {
            <div class="pension__next">
                <p><strong>"Damit es bis Alter " {until} " reicht"</strong></p>
                <ul>
                    <li>
                        "höchstens " <strong>{format_chf(d.max_monthly)} " pro Monat"</strong> " ausgeben, "
                        {format_chf(difference)} " weniger als geplant"
                    </li>
                    {(d.missing_capital > 0.0).then(|| view! {
                        <li>"oder " <strong>{format_chf(d.missing_capital)}</strong> " mehr Vermögen haben, heute"</li>
                    })}
                </ul>
            </div>
        }
        .into_any()
    };
    view! {
        <section class=if lasts { "card pension pension--good" } else { "card pension pension--gap" } aria-label="Ruhestand">
            <div class="pension__head">
                <span class="pension__icon" aria-hidden="true">{if lasts { "✓" } else { "!" }}</span>
                <div class="pension__text">
                    <h2 class="pension__title">{verdict(&d)}</h2>
                    <p class="pension__sub">
                        "Du brauchst " <strong>{format_chf(need)}</strong> " pro Monat. Möglich sind bis Alter " {until}
                        " höchstens " <strong>{format_chf(d.max_monthly)}</strong> ". In heutiger Kaufkraft."
                    </p>
                </div>
                <p class="pension__coverage">
                    <span class="pension__coverage-value">{format!("{:.0}%", (d.coverage * 100.0).floor())}</span>
                    <span class="pension__coverage-label">"gedeckt"</span>
                </p>
            </div>
            {coverage_bar(d.pensions_monthly.min(d.max_monthly), own, need)}
            <ul class="legend pension__legend">
                <li>
                    <span class="legend__swatch coverage__part--state"></span>
                    "AHV + PK " <strong>{format_chf(d.pensions_monthly)}</strong>{need_share(d.pensions_monthly, need)}
                    <Info about="AHV + PK">
                        "Bedarf und AHV steigen mit der Inflation. Die PK-Rente bleibt gleich hoch und verliert dadurch "
                        "jedes Jahr an Kaufkraft; dein Vermögen gleicht das aus. Die 13. AHV-Rente ist auf die Monate "
                        "verteilt. Steuern sind nicht eingerechnet, plane sie beim Bedarf mit ein."
                    </Info>
                </li>
                <li>
                    <span class="legend__swatch coverage__part--own"></span>
                    "aus eigenem Vermögen " <strong>{format_chf(own)}</strong>{need_share(own, need)}
                </li>
                {(!lasts).then(|| view! {
                    <li><span class="legend__swatch coverage__part--gap"></span>"Lücke " <strong>{format_chf(difference)}</strong></li>
                })}
            </ul>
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

/// One line for the inputs tab, so every change shows at once whether the money lasts.
#[component]
pub fn DrawdownBadge(drawdown: Drawdown) -> impl IntoView {
    if drawdown.need_monthly <= 0.0 {
        return view! {
            <p class="pension-badge" role="status">
                <span>"Trag deinen Bedarf pro Monat ein, dann zeigt sich, wie lange das Geld reicht."</span>
            </p>
        }
        .into_any();
    }
    let lasts = drawdown.runs_out.is_none();
    let text = format!("{} · höchstens {} pro Monat", verdict(&drawdown), format_chf(drawdown.max_monthly));
    view! {
        <p class=if lasts { "pension-badge pension-badge--good" } else { "pension-badge pension-badge--gap" } role="status">
            <StatusIcon passed=lasts />
            <span>{text}</span>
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
                _ if d.runs_out.is_some() && wealth - d.available > 0.5 => {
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

/// The assets today; what is saved or reached by retirement no longer matters.
#[component]
pub fn RetiredAssetsTable(summary: PlanSummary, assets: Vec<Asset>) -> impl IntoView {
    let parts = summary.assets.iter().map(|a| (asset_color(&assets, &a.asset_id), a.share_of_current_wealth)).collect();
    let bar =
        (summary.wealth.current > 0.0).then(|| view! { <div class="mixes">{mix_bar("Heute".to_owned(), parts)}</div> });
    let rows = assets
        .iter()
        .zip(summary.assets)
        .map(|(asset, row)| {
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
                        <span class="cell-detail">{format_whole_percent(row.share_of_current_wealth)}</span>
                    </td>
                    <td class="num">{format_percent(asset.expected_return)}</td>
                </tr>
            }
        })
        .collect_view();
    view! {
        <section class="card">
            <h2>"Anlagen" <Info about="Anlagen">"Beträge in CHF. Darunter der Anteil am Total, wie im Balken."</Info></h2>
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
                            <td class="num">{format_amount(summary.wealth.current)}</td>
                            <td></td>
                        </tr>
                    </tfoot>
                </table>
            </div>
        </section>
    }
}

/// Year by year: age, need, pensions, what is taken from the wealth and what is left.
#[component]
pub fn DrawdownTable(drawdown: Drawdown, open: RwSignal<bool>) -> impl IntoView {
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
        <section class="card">
            <More title="Alle Zahlen" detail="Jahr für Jahr als Tabelle" open>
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
            </More>
        </section>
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
                        "Dein Pensionierungsjahr " {year} " ist erreicht. Stell den Plan um: Dann siehst du, wie lange dein Geld "
                        "reicht und wie viel du pro Monat ausgeben kannst. Anlagen und Historie bleiben erhalten; Bedarf und "
                        "Renten übernimmt die App als Vorschlag."
                    </p>
                    <p class="muted">"Arbeitest du noch? Dann trag unter «Eingaben» → «Erweitert» ein späteres Pensionierungsjahr ein."</p>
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
