//! Read-only views of the figures: pension status, KPI tiles, per-asset table, checks,
//! projection table and returns.

use finanzapp_core::capital_tax::PayoutTax;
use finanzapp_core::summary::AssetSummary;
use finanzapp_core::{
    Asset, CheckKind, CheckResult, Performance, PerformanceSummary, PlanSummary, Projection, RowKind, YearGrowth,
    YearResult,
};
use leptos::prelude::*;

use super::info::Info;
use super::modal::Modal;
use super::wealth_chart::asset_color;
use super::yearly_charts::{CaseName, CaseSlides};
use crate::browser::{format_amount, format_chf, format_percent, format_signed_amount, format_whole_percent, today};

/// How the parts of the pension compare with the need: a bar with AHV + PK and the
/// pension from own wealth, a marker at the need and, if short, the gap hatched.
pub fn coverage_bar(state: f64, own: f64, required: f64) -> impl IntoView {
    let scale = state.max(0.0) + own.max(0.0);
    let scale = scale.max(required).max(1.0);
    let pct = |v: f64| format!("{:.2}%", (v.max(0.0) / scale * 100.0).min(100.0));
    let gap = (required - state - own).max(0.0);
    let marker_at_end = required / scale > 0.85; // label to the left, so it stays inside
    view! {
        <div class="coverage" aria-hidden="true">
            <div class="coverage__track">
                <span class="coverage__part coverage__part--state" style:width=pct(state)></span>
                <span class="coverage__part coverage__part--own" style:width=pct(own)></span>
                {(gap > 0.0).then(|| view! { <span class="coverage__part coverage__part--gap" style:width=pct(gap)></span> })}
            </div>
            <span class="coverage__marker" class:coverage__marker--end=marker_at_end style:left=pct(required)>
                <span class="coverage__marker-label">"Bedarf"</span>
            </span>
        </div>
    }
}

/// A part as a share of the need, like the headline's «gedeckt»: the parts add up to it.
pub fn need_share(part: f64, need: f64) -> impl IntoView {
    view! { <span class="pension__share">{format!(" · {:.0}% des Bedarfs", (part / need * 100.0).floor())}</span> }
}

/// What the tax takes when the pillar 3a is drawn, and what drawing it over some years would save.
pub fn payout_tax_line(tax: Option<PayoutTax>, retired: bool) -> Option<impl IntoView> {
    tax.filter(|t| t.tax >= 0.5).map(|t| {
        view! {
            <p class="muted pension__detail">
                {if retired { "Deine Säule 3a: Beim Bezug von " } else { "Säule 3a: Beim Bezug von " }} {format_chf(t.capital)}
                {(t.years > 1).then(|| format!(" über {} Jahre", t.years))}
                " gehen rund " <strong>{format_chf(t.tax)}</strong> " Steuern weg (" {format_percent((t.tax / t.capital * 1000.0).round() / 1000.0)}
                "). Das ist schon abgezogen."
                <Info about="Steuer beim Bezug der Säule 3a">
                    "Die Säule 3a wird beim Auszahlen einmal besteuert, getrennt vom Einkommen und tiefer. Je mehr du im selben Jahr "
                    "beziehst, desto höher ist der Satz. Mit mehreren 3a-Konten kannst du jedes Jahr eines beziehen. "
                    "Kanton und Anzahl Jahre wählst du unter «Plan». Die App rechnet mit den Steuern 2026 im Hauptort des Kantons, "
                    "für Alleinstehende ohne Kirchensteuer; ohne Kanton mit dem Durchschnitt aller Kantone. Bei Ehepaaren zählen die "
                    "Bezüge beider im selben Jahr meist zusammen, ebenso Kapital aus der Pensionskasse. Quelle: Steuerrechner des Bundes."
                </Info>
            </p>
        }
    })
}

/// The answer to «reicht es?» first: whether the pension gap is closed, how much of the
/// need is covered, and what would close a remaining gap.
#[component]
pub fn PensionStatus(summary: PlanSummary, retirement_year: i32, target_replacement_rate: f64) -> impl IntoView {
    let p = summary.pension;
    if p.required_monthly <= 0.0 {
        return view! {
            <section class="card pension" aria-label="Vorsorge">
                <h2 class="pension__title">"Noch keine Aussage zur Vorsorge"</h2>
                <p class="pension__sub">
                    "Trag unter «Plan» deinen Nettolohn ein. Daraus ergibt sich, wie viel du im Alter brauchst, "
                    "und ob AHV, Pensionskasse und dein Vermögen dafür reichen."
                </p>
            </section>
        }
        .into_any();
    }
    let pensions = p.pensions.clone();
    let estimated = pensions.any_estimated();
    let pension_fund_year = pensions.pension_fund_from;
    let (fund_monthly, fund_estimated) = (pensions.pension_fund_monthly, pensions.pension_fund_estimated);
    let pension_detail = view! {
        <Info about="AHV + PK">
            "AHV " {format_chf(pensions.ahv_monthly)} {pensions.ahv_estimated.then_some(" (geschätzt)")}
            ", 13-mal im Jahr · Pensionskasse " {format_chf(pensions.pension_fund_monthly)}
            {pensions.pension_fund_estimated.then_some(" (geschätzt)")} ", 12-mal im Jahr"
            {(pensions.pension_fund_at_retirement.round() != pensions.pension_fund_monthly.round()).then(|| format!(
                " ({} in Franken von {pension_fund_year})", format_chf(pensions.pension_fund_at_retirement)))}
            ". Alle Beträge in der Kaufkraft von heute."
            {pensions.any_estimated().then_some(" Genauere Werte kannst du unter «Plan» eintragen.")}
        </Info>
    };
    // If the wealth does not last until all pensions are paid, the figures are those of the years before.
    let short_until = p.bridge.as_ref().filter(|b| !b.is_enough).map(|b| b.until_year);
    let fund_waits = pension_fund_year > retirement_year;
    let (state, own, state_label) = match short_until {
        Some(_) if fund_waits => (0.0, p.total_monthly, "AHV + PK "),
        Some(_) => {
            let fund = fund_monthly.min(p.total_monthly);
            (fund, p.total_monthly - fund, if fund_estimated { "PK (geschätzt) " } else { "PK " })
        }
        None => (p.state_monthly, p.own_monthly, if estimated { "AHV + PK (geschätzt) " } else { "AHV + PK " }),
    };
    // Until all pensions are paid the wealth has to make up for them.
    let missing = if fund_waits { "fehlen dir AHV und zuerst auch die PK" } else { "fehlt dir die AHV" };
    let bridge = p.bridge.clone().map(|b| {
        let years = if b.years == 1 { "1 Jahr".to_owned() } else { format!("{} Jahre", b.years) };
        view! {
            <p class="muted pension__detail">
                {if b.is_enough {
                    view! {
                        "Bis " {b.until_year} " " {missing} ". Für diese " {years} " sind " <strong>{format_chf(b.capital)}</strong>
                        " deines Vermögens reserviert."
                    }.into_any()
                } else {
                    view! {
                        "Bis " {b.until_year} " " {missing} ". Um diese " {years} " zu überbrücken, bräuchtest du "
                        <strong>{format_chf(b.capital)}</strong> ", so viel hast du dann nicht. Die Zahlen oben gelten für diese Zeit, danach ist es mehr."
                    }.into_any()
                }}
                <Info about="Pensionierung vor 65">
                    "Die AHV rechnet die App ab 65 ohne Kürzung. Du könntest sie ab 63 beziehen, dann ist sie lebenslang tiefer. "
                    "Die Pensionskasse zahlt ab 58, hörst du noch früher auf, ab 60. Bis dahin ersetzt dein Vermögen die Renten; "
                    "dieses Geld rechnet die App vorsichtig ohne Rendite. Nicht eingerechnet: Bis 65 zahlst du weiter AHV-Beiträge, "
                    "auch ohne Lohn."
                </Info>
            </p>
        }
    });
    let closed = p.gap_closed;
    let difference = p.surplus_monthly.abs();
    let headline = if closed {
        "Vorsorgelücke geschlossen".to_owned()
    } else {
        format!("Vorsorgelücke: es fehlen {} pro Monat", format_chf(difference))
    };
    let next = if closed {
        view! {
            <p class="pension__next">
                "Reserve: " <strong>{format_chf(difference)} " pro Monat"</strong> " mehr als nötig."
            </p>
        }
        .into_any()
    } else {
        view! {
            <div class="pension__next">
                <p><strong>"So liesse sich die Lücke schliessen"</strong></p>
                <ul>
                    {p.extra_monthly_saving.map(|extra| view! {
                        <li>
                            <strong>{format!("+{} pro Monat", format_chf(extra))}</strong>
                            " zusätzlich sparen, ab nächstem Jahr bis zur Pensionierung (bei "
                            {format_percent(p.saving_return)} " Rendite p.a.)"
                        </li>
                    })}
                    <li>
                        "oder " <strong>{format_chf(p.missing_capital_real)}</strong>
                        " mehr Vermögen bei der Pensionierung (heutige Kaufkraft)"
                    </li>
                    <li class="muted">"oder später in Pension gehen, mehr Rendite annehmen oder den Bedarf senken (unter «Plan»)"</li>
                </ul>
            </div>
        }
        .into_any()
    };
    view! {
        <section class=if closed { "card pension pension--good" } else { "card pension pension--gap" } aria-label="Vorsorge">
            <div class="pension__head">
                <span class="pension__icon" aria-hidden="true">{if closed { "✓" } else { "!" }}</span>
                <div class="pension__text">
                    <h2 class="pension__title">{headline}</h2>
                    <p class="pension__sub">
                        "Ab " {retirement_year} " voraussichtlich " <strong>{format_chf(p.total_monthly)}</strong>
                        " pro Monat, Bedarf " {format_chf(p.required_monthly)} " (" {format_percent(target_replacement_rate)}
                        " des Nettolohns). In heutiger Kaufkraft."
                    </p>
                </div>
                <p class="pension__coverage">
                    <span class="pension__coverage-value">{format!("{:.0}%", (p.coverage * 100.0).floor())}</span>
                    <span class="pension__coverage-label">"gedeckt"</span>
                </p>
            </div>
            {coverage_bar(state, own, p.required_monthly)}
            <ul class="legend pension__legend">
                <li><span class="legend__swatch coverage__part--state"></span>{state_label}<strong>{format_chf(state)}</strong>{need_share(state, p.required_monthly)}{pension_detail}</li>
                <li><span class="legend__swatch coverage__part--own"></span>"aus eigenem Vermögen " <strong>{format_chf(own)}</strong>{need_share(own, p.required_monthly)}</li>
                {(!closed).then(|| view! {
                    <li><span class="legend__swatch coverage__part--gap"></span>"Lücke " <strong>{format_chf(difference)}</strong></li>
                })}
            </ul>
            {bridge}
            {payout_tax_line(p.payout_tax, false)}
            {next}
        </section>
    }
    .into_any()
}

/// One line for the inputs tab, so every change shows at once whether the gap is closed.
#[component]
pub fn PensionBadge(#[prop(into)] summary: Signal<PlanSummary>) -> impl IntoView {
    move || {
        let p = summary.with(|s| s.pension.clone());
        if p.required_monthly <= 0.0 {
            return view! {
                <p class="pension-badge" role="status">
                    <span>"Trag deinen Nettolohn ein, dann zeigt sich, ob die Vorsorge reicht."</span>
                </p>
            }
            .into_any();
        }
        let coverage = format!("{:.0}% des Bedarfs gedeckt", (p.coverage * 100.0).floor());
        let text = if p.gap_closed {
            format!("Vorsorgelücke geschlossen · {coverage}")
        } else {
            format!("Lücke {} pro Monat · {coverage}", format_chf(-p.surplus_monthly))
        };
        view! {
            <p class=if p.gap_closed { "pension-badge pension-badge--good" } else { "pension-badge pension-badge--gap" } role="status">
                <StatusIcon passed=p.gap_closed />
                <span>{text}</span>
            </p>
        }
        .into_any()
    }
}

/// One figure of a tile: label, value, detail.
fn kpi_figure(label: String, value: f64, detail: String) -> impl IntoView {
    view! {
        <div class="kpi__figure">
            <h3 class="kpi__label">{label}</h3>
            <p class="kpi__value">{format_chf(value)}</p>
            <p class="kpi__detail">{detail}</p>
        </div>
    }
}

/// Today beside retirement: first the wealth, then the income; and what is saved for it.
#[component]
pub fn KpiTiles(summary: PlanSummary, retirement_year: i32) -> impl IntoView {
    let PlanSummary { wealth, savings, pension, .. } = summary;
    view! {
        <section class="kpis kpis--pairs" aria-label="Kennzahlen">
            <article class="card kpi kpi--pair">
                {kpi_figure(
                    "Vermögen heute".to_owned(),
                    wealth.current,
                    format!("davon {} frei verfügbar (ohne 3a)", format_percent(wealth.available_share)),
                )}
                {kpi_figure(
                    format!("Bei Pensionierung {retirement_year}"),
                    wealth.at_retirement_real,
                    format!("in heutiger Kaufkraft · nominal {}", format_chf(wealth.at_retirement_nominal)),
                )}
            </article>
            <article class="card kpi kpi--pair">
                {kpi_figure(
                    "Nettolohn pro Monat".to_owned(),
                    savings.monthly_net_salary,
                    format!("{} Monatslöhne · {} pro Jahr", savings.salary_payments, format_chf(savings.annual_net_salary)),
                )}
                {kpi_figure(
                    format!("Rente pro Monat ab {retirement_year}"),
                    pension.total_monthly,
                    format!("{} pro Jahr, in heutiger Kaufkraft", format_chf(pension.total_annual)),
                )}
            </article>
            <article class="card kpi">
                {kpi_figure(
                    "Sparrate pro Monat".to_owned(),
                    savings.monthly,
                    format!("{} pro Jahr · {} des Nettolohns", format_chf(savings.annual), format_percent(savings.rate)),
                )}
            </article>
        </section>
    }
}

/// An amount with a share below it, as in the per-asset table.
fn amount_cell(amount: f64, share: f64) -> impl IntoView {
    view! {
        <td class="num">
            {format_amount(amount)}
            <span class="cell-detail">{format_whole_percent(share)}</span>
        </td>
    }
}

/// How the wealth is divided, as a bar in the colours of the assets: (colour, share).
pub fn mix_bar(label: String, parts: Vec<(String, f64)>) -> impl IntoView {
    view! {
        <div class="mix">
            <span class="mix__label">{label}</span>
            <span class="mix__bar" aria-hidden="true">
                {parts.into_iter().filter(|(_, share)| *share > 0.0).map(|(color, share)| view! {
                    <span style:background=color style:flex-grow=share.to_string()></span>
                }).collect_view()}
            </span>
        </div>
    }
}

/// «Anlagen» of the projection: one table per case, to swipe through like the charts.
#[component]
pub fn AssetsCard(active: RwSignal<usize>, table: impl Fn(usize) -> AnyView + 'static) -> impl IntoView {
    view! {
        <section class="card">
            <div class="chart-head">
                <h2>"Anlagen" <Info about="Anlagen">"Beträge in CHF. Darunter der Anteil am Total, wie im Balken."</Info></h2>
                <CaseName active />
            </div>
            <CaseSlides active slide=table />
        </section>
    }
}

/// The assets in one line each. On a phone what is saved and the price move below the name.
#[component]
pub fn AssetSummaryTable(summary: PlanSummary, retirement_year: i32, assets: Vec<Asset>) -> impl IntoView {
    let end_label = format!("Ende {}", retirement_year - 1);
    let price_label = format!("Kurs {retirement_year}");
    let PlanSummary { wealth, savings, assets: rows, .. } = summary;
    let has_prices = rows.iter().any(|a| a.unit_price_at_retirement.is_some());
    let category_of = |id: &str| assets.iter().find(|a| a.id == id).map(|a| a.category.label()).unwrap_or_default();
    let mix = |share: fn(&AssetSummary) -> f64| -> Vec<_> {
        rows.iter().map(|a| (asset_color(&assets, &a.asset_id), share(a))).collect()
    };
    let bars = (wealth.current > 0.0).then(|| {
        view! {
            <div class="mixes">
                {mix_bar("Heute".to_owned(), mix(|a| a.share_of_current_wealth))}
                {mix_bar(end_label.clone(), mix(|a| a.share_at_retirement))}
            </div>
        }
    });
    view! {
            {bars}
            <div class="table-scroll">
                <table class="table asset-table">
                    <thead>
                        <tr>
                            <th>"Anlage"</th>
                            <th class="num asset-table__wide">"Sparen / Monat"</th>
                            <th class="num">"Heute"</th>
                            <th class="num">{end_label}</th>
                            {has_prices.then(|| view! { <th class="num asset-table__wide">{price_label.clone()}</th> })}
                        </tr>
                    </thead>
                    <tbody>
                        {rows
                            .iter()
                            .map(|a| {
                                let color = asset_color(&assets, &a.asset_id);
                                let category = category_of(&a.asset_id);
                                let monthly = a.annual_contribution / 12.0;
                                view! {
                                    <tr>
                                        <td>
                                            <span class="asset-name">
                                                <span class="legend__swatch" style:background=color></span>
                                                <span>
                                                    {a.name.clone()}
                                                    {(a.name != category).then(|| view! {
                                                        <span class="cell-detail asset-table__wide">{category}</span>
                                                    })}
                                                    {(monthly > 0.0).then(|| view! {
                                                        <span class="cell-detail asset-table__narrow">
                                                            "+" {format_amount(monthly)} " / Monat"
                                                        </span>
                                                    })}
                                                    {a.unit_price_at_retirement.map(|price| view! {
                                                        <span class="cell-detail asset-table__narrow">
                                                            {price_label.clone()} ": " {format_amount(price)}
                                                        </span>
                                                    })}
                                                </span>
                                            </span>
                                        </td>
                                        <td class="num asset-table__wide">
                                            {format_amount(monthly)}
                                            <span class="cell-detail">{format_whole_percent(a.share_of_contributions)}</span>
                                        </td>
                                        {amount_cell(a.current_balance, a.share_of_current_wealth)}
                                        {amount_cell(a.value_at_retirement, a.share_at_retirement)}
                                        {has_prices.then(|| view! {
                                            <td class="num asset-table__wide">
                                                {a.unit_price_at_retirement.map_or("–".to_owned(), format_amount)}
                                            </td>
                                        })}
                                    </tr>
                                }
                            })
                            .collect_view()}
                    </tbody>
                    <tfoot>
                        <tr>
                            <td>
                                "Total"
                                <span class="cell-detail asset-table__narrow">"+" {format_amount(savings.monthly)} " / Monat"</span>
                            </td>
                            <td class="num asset-table__wide">{format_amount(savings.monthly)}</td>
                            <td class="num">{format_amount(wealth.current)}</td>
                            <td class="num">{format_amount(wealth.at_retirement_nominal)}</td>
                            {has_prices.then(|| view! { <td class="asset-table__wide"></td> })}
                        </tr>
                    </tfoot>
                </table>
            </div>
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

/// An invalid input as the notice shows it.
#[derive(Clone, Debug, PartialEq)]
pub struct ShownIssue {
    /// The validation path, which also marks the input (`data-path`).
    pub path: String,
    /// Where it is, in words, e.g. «ETF – Stand heute».
    pub place: String,
    pub message: String,
}

/// Says nothing while every integrity check passes. Otherwise a notice with only the
/// invalid inputs and the failed checks: they matter only when something is off.
#[component]
pub fn ChecksPanel(
    #[prop(into)] checks: Signal<Vec<CheckResult>>,
    #[prop(into)] issues: Signal<Vec<ShownIssue>>,
    /// Leads to the input of an issue, by its path.
    #[prop(into)]
    on_show_issue: Callback<String>,
    /// The plan's year if it can be closed: on its last day and after it.
    #[prop(into)]
    year_over: Signal<Option<i32>>,
    /// Opens the year-end closing.
    #[prop(into)]
    on_close_year: Callback<()>,
) -> impl IntoView {
    move || {
        let issues = issues.get();
        let year_over = year_over.get();
        // The pension gap is a result, not a fault: it has its own card (PensionStatus).
        // A year that is over is nothing wrong either: it gets a card with the way on.
        let failed: Vec<_> = checks
            .get()
            .into_iter()
            .filter(|check| !check.passed && check.kind == CheckKind::Integrity)
            .filter(|check| !(year_over.is_some() && check.id == "current-year-matches-date"))
            .collect();
        let closing = year_over.map(|year| {
            view! {
                <section class="card stack" role="status">
                    <h2>"Das Jahr " {year} {if year == today().year { " endet heute" } else { " ist vorbei" }}</h2>
                    <p class="muted">
                        "Schliesse es ab: Du trägst die Stände am 31.12." {year} " ein, danach rechnet der Plan ab "
                        {year + 1} " weiter. Hast du die Zahlen noch nicht, hat es Zeit."
                    </p>
                    <div>
                        <button type="button" class="button button--primary" on:click=move |_| on_close_year.run(())>
                            "Jahr " {year} " abschliessen …"
                        </button>
                    </div>
                </section>
            }
        });
        let problems = (!issues.is_empty() || !failed.is_empty()).then(|| view! {
            <section class="card checks-notice" role="status">
                <h2>"Bitte prüfen"</h2>
                {(!issues.is_empty()).then(|| view! {
                    <p class="muted checks-notice__note">
                        "Solange eine Eingabe ungültig ist, wird nichts gespeichert, und die Zahlen zeigen den letzten gültigen Stand."
                    </p>
                })}
                <ul class="checks">
                    {issues.into_iter().map(|ShownIssue { path, place, message }| view! {
                        <li class="check">
                            <StatusIcon passed=false />
                            <span>
                                <button type="button" class="link-button" on:click=move |_| on_show_issue.run(path.clone())>
                                    {place}
                                </button>
                                ": " {message}
                            </span>
                        </li>
                    }).collect_view()}
                    {failed.into_iter().map(|check| view! {
                        <li class="check">
                            <StatusIcon passed=false />
                            <span><strong>{check.label}</strong><span class="muted">" — " {check.detail}</span></span>
                        </li>
                    }).collect_view()}
                </ul>
            </section>
        });
        view! { {closing} {problems} }
    }
}

/// A year with its kind, unless it is a forecast like most.
fn year_cell(year: i32, kind: RowKind) -> impl IntoView {
    view! {
        <td class="sticky-col">
            {year}
            {(kind != RowKind::Forecast).then(|| view! {
                <span class=format!("tag tag--{}", kind.key())>{kind.label()}</span>
            })}
        </td>
    }
}

/// A button that opens the figures behind the charts in a window: for looking up, so not on
/// the page itself.
#[component]
pub fn AllFigures(
    /// The tables.
    #[prop(into)]
    content: ViewFn,
) -> impl IntoView {
    let open = RwSignal::new(false);
    let content = StoredValue::new(content);
    view! {
        <button type="button" class="button all-figures" on:click=move |_| open.set(true)>"Alle Zahlen"</button>
        <Show when=move || open.get()>
            <Modal label="Alle Zahlen" on_close=move |()| open.set(false)>
                <div class="close-year figures stack">
                    <h2>"Alle Zahlen"</h2>
                    {content.with_value(ViewFn::run)}
                    <div class="modal__actions">
                        <button type="button" class="button button--primary" on:click=move |_| open.set(false)>"Schliessen"</button>
                    </div>
                </div>
            </Modal>
        </Show>
    }
}

/// The figures behind the charts, year by year.
#[component]
pub fn ProjectionTable(
    projection: Projection,
    growth: Vec<YearGrowth>,
    /// Shown one by one: all but the emergency fund.
    assets: Vec<Asset>,
) -> impl IntoView {
    let details = projection.rows.clone();
    let names = assets.clone();
    view! {
                <p class="muted">
    "Beträge in CHF, Vermögen jeweils Ende Jahr. Sparen und Rendite ergeben zusammen, wie stark es sich im Jahr verändert hat; "
    "eine Rendite unter null ist ein Verlust. «Ziel» ist der Anteil am Vermögen bei der Pensionierung, den du auch ohne "
    "weitere Einzahlungen erreichst. Im ersten Jahr fehlt das Vorjahr zum Vergleich."
    </p>
                <div class="table-scroll">
                    <table class="table projection-table">
                        <thead>
                            <tr>
                                <th class="sticky-col">"Jahr"</th>
                                <th class="num">"Vermögen"</th>
                                <th class="num">"Sparen"</th>
                                <th class="num">"Rendite"</th>
                                <th class="num">"Ziel"</th>
                            </tr>
                        </thead>
                        <tbody>
                            {projection.rows.into_iter().map(|row| {
                                let progress = format!("{:.1}%", (row.goal_progress * 100.0).clamp(0.0, 100.0));
                                // The first year has none before it to compare with.
                                let growth = growth.iter().find(|g| g.year == row.year);
                                let amount = |value: Option<f64>| value.map_or("–".to_owned(), format_signed_amount);
                                let (savings, returns) = (growth.map(|g| g.savings), growth.map(|g| g.returns));
                                view! {
                                    <tr class=format!("row--{}", row.kind.key())>
                                        {year_cell(row.year, row.kind)}
                                        <td class="num strong">{format_amount(row.total)}</td>
                                        <td class="num">{amount(savings)}</td>
                                        <td class="num" class:negative=returns.is_some_and(|r| r < 0.0)>{amount(returns)}</td>
                                        <td class="num">
                                            <span class="progress">
                                                {format_whole_percent(row.goal_progress)}
                                                <span class="progress__bar"><span style:width=progress></span></span>
                                            </span>
                                        </td>
                                    </tr>
                                }
                            }).collect_view()}
                        </tbody>
                    </table>
                </div>
                {(!assets.is_empty()).then(|| view! {
                <h3>"Pro Anlage"</h3>
                <p class="muted">"Ohne den Notgroschen. Im Vermögen oben ist er enthalten."</p>
                    <div class="table-scroll">
                        <table class="table projection-table">
                            <thead>
                                <tr>
                                    <th class="sticky-col">"Jahr"</th>
                                    {names.into_iter().map(|a| view! { <th class="num">{a.name}</th> }).collect_view()}
                                </tr>
                            </thead>
                            <tbody>
                                {details.into_iter().map(|row| view! {
                                    <tr class=format!("row--{}", row.kind.key())>
                                        {year_cell(row.year, row.kind)}
                                        {assets.iter().map(|a| {
                                            let balance = row.balances.get(&a.id).copied().unwrap_or(0.0);
                                            view! { <td class="num">{format_amount(balance)}</td> }
                                        }).collect_view()}
                                    </tr>
                                }).collect_view()}
                            </tbody>
                        </table>
                    </div>
                })}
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
                    <span class="cell-detail" class:negative=r.gain < 0.0>{format_signed_amount(r.gain)}</span>
                }.into_any(),
            }}
        </td>
    }
}

fn summary_row(name: String, summary: &PerformanceSummary, expected: Option<f64>) -> impl IntoView {
    view! {
        <tr>
            <td>{name}</td>
            <td class="num">
                <span class="strong">{format_rate(summary.average_rate)}</span>
                {expected.map(|e| view! {
                    <span class="cell-detail asset-table__narrow">"Annahme " {format_percent(e)}</span>
                })}
            </td>
            <td class="num asset-table__wide">{expected.map(format_percent).unwrap_or_default()}</td>
            <td class="num" class:negative=summary.total_gain < 0.0>
                {format_signed_amount(summary.total_gain)}
                <span class="cell-detail asset-table__narrow">"eingezahlt " {format_amount(summary.total_contributions)}</span>
            </td>
            <td class="num asset-table__wide">{format_amount(summary.total_contributions)}</td>
        </tr>
    }
}

/// One year on a phone: the total, below it a line per asset.
fn year_block(year: String, total: Option<&YearResult>, assets: Vec<(String, &YearResult)>) -> impl IntoView {
    let line = |name: String, result: &YearResult| {
        view! {
            <span>{name}</span>
            <span class="num">{format_rate(result.rate)}</span>
            <span class="num" class:negative=result.gain < 0.0>{format_signed_amount(result.gain)}</span>
        }
    };
    view! {
        <li>
            <div class="year-returns__line year-returns__total">{total.map(|t| line(year, t))}</div>
            {assets.into_iter().map(|(name, r)| view! { <div class="year-returns__line">{line(name, r)}</div> }).collect_view()}
        </li>
    }
}

/// Actual returns per asset and year, computed from the recorded history.
#[component]
pub fn ReturnsView(performance: Performance) -> impl IntoView {
    let Performance { evaluated_years, running_year, assets, total } = performance;
    // Framed green or red by the gain over all years.
    let (gained, lost) = (total.total_gain > 0.0, total.total_gain < 0.0);
    let year_label =
        move |year: i32| if Some(year) == running_year { format!("{year} bisher") } else { year.to_string() };
    let body = if evaluated_years.is_empty() {
        view! {
            <p class="banner">
                "Für die Rendite braucht es den Stand am Ende des letzten Jahres oder zwei aufeinanderfolgende Jahre in der Historie: "
                "der Endstand des Vorjahres ist der Anfangsstand. Erfasse sie unten in der Historie "
                "mit Stand und eingezahltem Betrag."
            </p>
        }
        .into_any()
    } else {
        let (first, last) = (evaluated_years[0], evaluated_years[evaluated_years.len() - 1]);
        let range = if first == last { year_label(first) } else { format!("{first}–{}", year_label(last)) };
        let year_rows = evaluated_years
            .iter()
            .enumerate()
            .map(|(i, year)| {
                view! {
                    <tr>
                        <td>{year_label(*year)}</td>
                        {assets.iter().map(|a| rate_cell(a.summary.years.get(i))).collect_view()}
                        {rate_cell(total.years.get(i))}
                    </tr>
                }
            })
            .collect_view();
        // Every asset is a column in the table, too many for a phone: there each year is a block, the latest on top.
        let year_blocks = evaluated_years
            .iter()
            .enumerate()
            .rev()
            .map(|(i, year)| {
                let held = |r: &&YearResult| r.rate.is_some() || r.gain != 0.0;
                let results = assets
                    .iter()
                    .filter_map(|a| Some((a.name.clone(), a.summary.years.get(i).filter(held)?)))
                    .collect();
                year_block(year_label(*year), total.years.get(i), results)
            })
            .collect_view();
        view! {
            <h3>"Pro Jahr"</h3>
            <ul class="year-returns">{year_blocks}</ul>
            <div class="table-scroll returns-wide">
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
                <table class="table asset-table">
                    <thead>
                        <tr>
                            <th>"Anlage"</th>
                            <th class="num">"Ø Rendite p.a."</th>
                            <th class="num asset-table__wide">"Annahme"</th>
                            <th class="num">"Gewinn"</th>
                            <th class="num asset-table__wide">"Eingezahlt"</th>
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
        <section class="card" class:card--gain=gained class:card--loss=lost>
            <h2>"Rendite" <Info about="Rendite">
                "Erzielte Rendite aus der Historie, Beträge in CHF: Gewinn = Endstand − Anfangsstand − Einzahlungen, geteilt durch "
                "Anfangsstand plus etwa die halben Einzahlungen (sie fliessen übers Jahr verteilt; mit Einzahlungstag genauer "
                "gewichtet). Der Durchschnitt verkettet die "
                "Jahresrenditen und ist damit unabhängig von der Höhe der Einzahlungen. Das laufende Jahr zählt mit den heutigen "
                "Ständen aus «Plan» und den geplanten Sparraten bis jetzt (diesen Monat ab dem Einzahlungstag); in den Durchschnitt kommt es erst, wenn es "
                "abgeschlossen ist. Der Rahmen ist grün bei Gewinn über alle Jahre und rot bei Verlust."
            </Info></h2>
            {body}
        </section>
    }
}
