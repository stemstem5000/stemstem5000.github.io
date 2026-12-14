//! Read-only views of the figures: KPI tiles, per-asset table, checks,
//! projection table and returns.

use finanzapp_core::{
    Asset, CheckResult, Performance, PerformanceSummary, PlanSummary, Projection, ValidationIssue, YearResult,
};
use leptos::prelude::*;

use crate::browser::{format_chf, format_percent};

#[component]
pub fn KpiTiles(summary: PlanSummary, retirement_year: i32) -> impl IntoView {
    let PlanSummary { wealth, pension, savings, .. } = summary;
    let tiles = [
        (
            "Vermögen heute".to_owned(),
            format_chf(wealth.current),
            format!("{} frei verfügbar", format_percent(wealth.available_share)),
        ),
        (
            format!("Vermögen {retirement_year} (nominal)"),
            format_chf(wealth.at_retirement_nominal),
            format!("real {}", format_chf(wealth.at_retirement_real)),
        ),
        (
            "Rente pro Monat".to_owned(),
            format_chf(pension.total_monthly),
            format!(
                "Bedarf {} · Überschuss {}",
                format_chf(pension.required_monthly),
                format_chf(pension.surplus_monthly)
            ),
        ),
        (
            "Sparrate pro Monat".to_owned(),
            format_chf(savings.monthly),
            format!("Sparquote {}", format_percent(savings.rate)),
        ),
    ];
    view! {
        <section class="kpis" aria-label="Kennzahlen">
            {tiles
                .into_iter()
                .map(|(label, value, detail)| {
                    view! {
                        <article class="card kpi">
                            <h3 class="kpi__label">{label}</h3>
                            <p class="kpi__value">{value}</p>
                            <p class="kpi__detail">{detail}</p>
                        </article>
                    }
                })
                .collect_view()}
        </section>
    }
}

#[component]
pub fn AssetSummaryTable(summary: PlanSummary, retirement_year: i32) -> impl IntoView {
    let last_year = retirement_year - 1;
    let PlanSummary { wealth, pension, savings, assets } = summary;
    let facts = [
        ("Vermögen investiert (3a + 3b)", wealth.current_invested),
        ("Vermögen ohne 3a", wealth.current_excluding_pillar3a),
        ("Vermögen 3b (investiert)", wealth.current_free_invested),
        ("Eigenrente / Monat (real)", pension.own_monthly),
        ("AHV + PK / Monat", pension.state_monthly),
        ("Rente jährlich", pension.total_annual),
        ("Sparrate / Jahr", savings.annual),
        ("Jahreslohn netto", savings.annual_net_salary),
    ];
    view! {
        <section class="card">
            <h2>"Kennzahlen pro Anlage"</h2>
            <div class="table-scroll">
                <table class="table">
                    <thead>
                        <tr>
                            <th>"Anlage"</th>
                            <th class="num">"Heute"</th>
                            <th class="num">"Ende Jahr (Schätzung)"</th>
                            <th class="num">{last_year}</th>
                            <th class="num">"Sparen / Jahr"</th>
                            <th class="num">"Anteil Sparrate"</th>
                            <th class="num">"Anteil heute"</th>
                            <th class="num">"Anteil " {last_year}</th>
                            <th class="num">"Kurs " {retirement_year}</th>
                        </tr>
                    </thead>
                    <tbody>
                        {assets
                            .into_iter()
                            .map(|a| {
                                view! {
                                    <tr>
                                        <td>{a.name}</td>
                                        <td class="num">{format_chf(a.current_balance)}</td>
                                        <td class="num">{format_chf(a.year_end_estimate)}</td>
                                        <td class="num">{format_chf(a.value_at_retirement)}</td>
                                        <td class="num">{format_chf(a.annual_contribution)}</td>
                                        <td class="num">{format_percent(a.share_of_contributions)}</td>
                                        <td class="num">{format_percent(a.share_of_current_wealth)}</td>
                                        <td class="num">{format_percent(a.share_at_retirement)}</td>
                                        <td class="num">{a.unit_price_at_retirement.map_or("–".to_owned(), format_chf)}</td>
                                    </tr>
                                }
                            })
                            .collect_view()}
                    </tbody>
                </table>
            </div>
            <dl class="facts">
                {facts
                    .into_iter()
                    .map(|(label, value)| view! { <div><dt>{label}</dt><dd>{format_chf(value)}</dd></div> })
                    .collect_view()}
            </dl>
        </section>
    }
}

#[component]
pub fn StatusIcon(passed: bool) -> impl IntoView {
    view! {
        <span class=if passed { "status-icon status-icon--good" } else { "status-icon status-icon--critical" } aria-hidden="true">
            {if passed { "✓" } else { "!" }}
        </span>
    }
}

/// Shows validation errors of the draft and the consistency checks of the results.
#[component]
pub fn ChecksPanel(
    #[prop(into)] checks: Signal<Vec<CheckResult>>,
    #[prop(into)] issues: Signal<Vec<ValidationIssue>>,
) -> impl IntoView {
    view! {
        <section class="card">
            <h2>"Konsistenz"</h2>
            {move || {
                let issues = issues.get();
                (!issues.is_empty()).then(|| view! {
                    <ul class="checks">
                        {issues.into_iter().map(|issue| view! {
                            <li class="check">
                                <StatusIcon passed=false />
                                <span><strong>"Ungültige Eingabe"</strong> " " <code>{issue.path}</code> ": " {issue.message}</span>
                            </li>
                        }).collect_view()}
                    </ul>
                })
            }}
            <ul class="checks">
                {move || checks.get().into_iter().map(|check| view! {
                    <li class="check">
                        <StatusIcon passed=check.passed />
                        <span>
                            <strong>{check.label}</strong>
                            <span class="muted">" — " {if check.passed { "OK" } else { "nicht erfüllt" }} " · " {check.detail}</span>
                        </span>
                    </li>
                }).collect_view()}
            </ul>
        </section>
    }
}

#[component]
pub fn ProjectionTable(projection: Projection, assets: Vec<Asset>) -> impl IntoView {
    let header_assets = assets.clone();
    view! {
        <section class="card">
            <h2>"Projektion"</h2>
            <p class="muted">"«Wert bei Pension» = Bestand des Jahres, ohne weitere Einzahlungen bis zur Pensionierung verzinst."</p>
            <div class="table-scroll">
                <table class="table">
                    <thead>
                        <tr>
                            <th>"Jahr"</th>
                            <th>"Art"</th>
                            {header_assets.into_iter().map(|a| view! { <th class="num">{a.name}</th> }).collect_view()}
                            <th class="num">"Total"</th>
                            <th class="num">"Zuwachs"</th>
                            <th class="num">"Anteil Sparen"</th>
                            <th class="num">"Wert bei Pension"</th>
                            <th class="num">"real"</th>
                            <th class="num">"Ziel kumuliert"</th>
                            <th class="num">"Zielanteil"</th>
                        </tr>
                    </thead>
                    <tbody>
                        {projection.rows.into_iter().map(|row| {
                            let cells = assets.iter().map(|a| {
                                let balance = row.balances.get(&a.id).copied().unwrap_or(0.0);
                                view! { <td class="num">{format_chf(balance)}</td> }
                            }).collect_view();
                            view! {
                                <tr class=format!("row--{}", row.kind.key())>
                                    <td>{row.year}</td>
                                    <td><span class=format!("tag tag--{}", row.kind.key())>{row.kind.label()}</span></td>
                                    {cells}
                                    <td class="num strong">{format_chf(row.total)}</td>
                                    <td class="num">{format_chf(row.total_change)}</td>
                                    <td class="num">{format_percent(row.contribution_share_of_change)}</td>
                                    <td class="num">{format_chf(row.value_at_retirement_nominal)}</td>
                                    <td class="num">{format_chf(row.value_at_retirement_real)}</td>
                                    <td class="num">{format_percent(row.goal_progress)}</td>
                                    <td class="num">{format_percent(row.goal_share)}</td>
                                </tr>
                            }
                        }).collect_view()}
                    </tbody>
                </table>
            </div>
        </section>
    }
}

fn format_rate(rate: Option<f64>) -> String {
    rate.map_or("–".to_owned(), format_percent)
}

fn rate_cell(result: Option<&YearResult>) -> impl IntoView {
    view! {
        <td class="num">
            {match result {
                None => "–".into_any(),
                Some(r) => view! {
                    <span>{format_rate(r.rate)}</span>
                    <span class="cell-detail">{format_chf(r.gain)}</span>
                }.into_any(),
            }}
        </td>
    }
}

fn summary_row(name: String, summary: &PerformanceSummary, expected: Option<f64>) -> impl IntoView {
    view! {
        <tr>
            <td>{name}</td>
            <td class="num strong">{format_rate(summary.average_rate)}</td>
            <td class="num">{expected.map(format_percent).unwrap_or_default()}</td>
            <td class="num">{format_chf(summary.total_gain)}</td>
            <td class="num">{format_chf(summary.total_contributions)}</td>
        </tr>
    }
}

/// Actual returns per asset and year, computed from the recorded history.
#[component]
pub fn ReturnsView(performance: Performance) -> impl IntoView {
    let Performance { evaluated_years, assets, total } = performance;
    let body = if evaluated_years.is_empty() {
        view! {
            <p class="banner">
                "Für die Rendite braucht es mindestens zwei aufeinanderfolgende Jahre in der Historie, z. B. 2024 und 2025: "
                "der Endstand des Vorjahres ist der Anfangsstand. Erfasse sie unter «Eingaben» → «Historie» "
                "mit Stand und eingezahltem Betrag."
            </p>
        }
        .into_any()
    } else {
        let range = format!("{}–{}", evaluated_years[0], evaluated_years[evaluated_years.len() - 1]);
        let year_rows = evaluated_years
            .iter()
            .enumerate()
            .map(|(i, year)| {
                view! {
                    <tr>
                        <td>{*year}</td>
                        {assets.iter().map(|a| rate_cell(a.summary.years.get(i))).collect_view()}
                        {rate_cell(total.years.get(i))}
                    </tr>
                }
            })
            .collect_view();
        view! {
            <h3>"Pro Jahr"</h3>
            <div class="table-scroll">
                <table class="table returns-table">
                    <thead>
                        <tr>
                            <th>"Jahr"</th>
                            {assets.iter().map(|a| view! { <th class="num">{a.name.clone()}</th> }).collect_view()}
                            <th class="num">"Total"</th>
                        </tr>
                    </thead>
                    <tbody>{year_rows}</tbody>
                </table>
            </div>
            <h3>"Zusammenfassung " {range}</h3>
            <div class="table-scroll">
                <table class="table">
                    <thead>
                        <tr>
                            <th>"Anlage"</th>
                            <th class="num">"Ø Rendite p.a."</th>
                            <th class="num">"Annahme"</th>
                            <th class="num">"Gewinn"</th>
                            <th class="num">"Eingezahlt"</th>
                        </tr>
                    </thead>
                    <tbody>
                        {assets.iter().map(|a| summary_row(a.name.clone(), &a.summary, Some(a.expected_return))).collect_view()}
                        {summary_row("Total".to_owned(), &total, None)}
                    </tbody>
                </table>
            </div>
        }
        .into_any()
    };

    view! {
        <section class="card">
            <h2>"Rendite"</h2>
            <p class="muted">
                "Erzielte Rendite aus der Historie: Gewinn = Endstand − Anfangsstand − Einzahlungen, geteilt durch "
                "Anfangsstand plus halbe Einzahlungen (sie fliessen übers Jahr verteilt). Der Durchschnitt verkettet die "
                "Jahresrenditen und ist damit unabhängig von der Höhe der Einzahlungen."
            </p>
            {body}
        </section>
    }
}
