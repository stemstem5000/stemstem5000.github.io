//! Read-only views of the figures: pension status, KPI tiles, per-asset table, checks,
//! projection table and returns.

use finanzapp_core::capital_tax::PayoutTax;
use finanzapp_core::shown_name;
use finanzapp_core::summary::AssetSummary;
use finanzapp_core::{
    Asset, CheckKind, CheckResult, GapCoverage, Performance, PerformanceSummary, PlanSummary, Projection, RowKind,
    YearGrowth, YearResult,
};
use leptos::prelude::*;
use spaces_core::lang::tr;
use spaces_core::trf;

use super::info::Info;
use super::modal::Modal;
use super::returns_chart::{AgainstAssumption, YearlyReturns};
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
                <span class="coverage__marker-label">{tr("Bedarf", "Needed")}</span>
            </span>
        </div>
    }
}

/// A part as a share of the need, like the headline's «gedeckt»: the parts add up to it.
pub fn need_share(part: f64, need: f64) -> impl IntoView {
    view! { <span class="pension__share">{trf!(" · {:.0}% des Bedarfs", " · {:.0}% of what you need", (part / need * 100.0).floor())}</span> }
}

/// What the tax takes when the pillar 3a is drawn, in today's money. Before retirement also what
/// the pillar 3a will be then (the amount and the year), since the projection shows that.
pub fn payout_tax_line(tax: Option<PayoutTax>, then: Option<(f64, i32)>) -> Option<impl IntoView> {
    let retired = then.is_none();
    tax.filter(|t| t.tax >= 0.5).map(|t| {
        // Without inflation both amounts are the same.
        let then = then.filter(|(amount, _)| (amount - t.capital).abs() >= 1.0).map(|(amount, year)| {
            trf!(
                " in heutiger Kaufkraft ({} bei der Pensionierung {year})",
                " in today's purchasing power ({} at retirement in {year})",
                format_chf(amount)
            )
        });
        view! {
            <p class="muted pension__detail">
                {if retired { tr("Deine Säule 3a: Beim Bezug von ", "Your pillar 3a: when you draw ") } else { tr("Säule 3a: Beim Bezug von ", "Pillar 3a: when you draw ") }} {format_chf(t.capital)} {then}
                {(t.years > 1).then(|| trf!(" über {} Jahre", " over {} years", t.years))}
                {tr(" gehen rund ", ", about ")} <strong>{format_chf(t.tax)}</strong> {tr(" Steuern weg (", " goes to taxes (")} {format_percent((t.tax / t.capital * 1000.0).round() / 1000.0)}
                {tr("). Das ist schon abgezogen.", "). This is already deducted.")}
                <Info about=tr("Steuer beim Bezug der Säule 3a", "Tax on drawing the pillar 3a")>
                    {tr("Die Säule 3a wird beim Auszahlen einmal besteuert, getrennt vom Einkommen und tiefer. Je mehr du im selben Jahr ", "The pillar 3a is taxed once when it is paid out, separately from your income and at a lower rate. The more you draw in the same ")}
                    {tr("beziehst, desto höher ist der Satz. Mit mehreren 3a-Konten kannst du jedes Jahr eines beziehen. ", "year, the higher the rate. With several 3a accounts you can draw one each year. ")}
                    {tr("Kanton und Anzahl Jahre wählst du unter «Plan». Die App rechnet mit den Steuern 2026 im Hauptort des Kantons, ", "You choose the canton and the number of years under “Plan”. The app uses the taxes of 2026 in the capital of the canton, ")}
                    {tr("für Alleinstehende ohne Kirchensteuer; ohne Kanton mit dem Durchschnitt aller Kantone. Bei Ehepaaren zählen die ", "for single people without church tax; without a canton it uses the average of all cantons. For married couples, what both ")}
                    {tr("Bezüge beider im selben Jahr meist zusammen, ebenso Kapital aus der Pensionskasse. Quelle: Steuerrechner des Bundes.", "draw in the same year usually counts together, and so does capital from the pension fund. Source: tax calculator of the Swiss Confederation.")}
                </Info>
            </p>
        }
    })
}

/// How many times the own wealth closes the gap that AHV and PK leave, and in how many runs.
fn gap_line(gap: GapCoverage) -> impl IntoView {
    let open = format_chf(gap.gap_monthly);
    let percent = format_whole_percent(gap.times);
    let is_once = gap.times == 1.0;
    let covers = if gap.times < 1.0 {
        trf!("Dein Vermögen deckt davon {percent}.", "Your wealth covers {percent} of it.")
    } else if gap.is_more {
        trf!("Dein Vermögen deckt sie mehr als {}-mal.", "Your wealth covers it more than {} times.", gap.times)
    } else if is_once {
        tr("Dein Vermögen deckt sie gerade.", "Your wealth just covers it.").to_owned()
    } else {
        trf!("Dein Vermögen deckt sie {}-mal.", "Your wealth covers it {} times.", gap.times)
    };
    let chance = gap.chance.map(|chance| {
        let (once, often) = (format_whole_percent(chance.once), format_whole_percent(chance.times));
        if is_once {
            trf!(
                "In {once} der Börsenverläufe deckt es sie ganz.",
                "In {once} of the market courses it covers all of it."
            )
        } else if gap.times < 1.0 {
            trf!(
                "In {once} der Börsenverläufe deckt es sie ganz, in {often} mindestens zu {percent}.",
                "In {once} of the market courses it covers all of it, in {often} at least {percent}."
            )
        } else {
            trf!(
                "In {once} der Börsenverläufe deckt es sie ganz, in {often} mindestens {}-mal.",
                "In {once} of the market courses it covers all of it, in {often} at least {} times.",
                gap.times
            )
        }
    });
    view! {
        <p class="pension__gap">
            {trf!("AHV und PK lassen eine Lücke von {open} pro Monat. ", "AHV and PK leave a gap of {open} per month. ")} <strong>{covers}</strong> " " {chance} " "
            <Info about=tr("Deckung der Lücke", "How the gap is covered")>
                {tr("AHV und PK bekommst du ohnehin, dein Vermögen muss nur den Rest deines Bedarfs decken. ", "You get AHV and PK anyway, your wealth only has to cover the rest of what you need. ")}
                {tr("Darum heisst «150% gedeckt» oft, dass es viel mehr als das Nötige bringt. ", "So “150% covered” often means that it brings much more than necessary. ")}
                {tr("Wie oft es die Lücke deckt, rechnet die App mit deiner erwarteten Rendite in jedem Jahr und deiner Entnahmerate. ", "How many times it covers the gap is calculated with your expected return every year and your withdrawal rate. ")}
                {tr("Die Prozentzahlen der Börsenverläufe kommen aus «Risiko»: Dort wechseln gute und schlechte Jahre, und das Geld muss bis zum geplanten Alter reichen.", "The percentages of the market courses come from “Risk”: good and bad years alternate there, and the money has to last until the planned age.")}
            </Info>
        </p>
    }
}

/// The answer to «reicht es?» first: whether the pension gap is closed, how much of the
/// need is covered, and what would close a remaining gap.
#[component]
pub fn PensionStatus(
    summary: PlanSummary,
    retirement_year: i32,
    target_replacement_rate: f64,
    gap: Option<GapCoverage>,
) -> impl IntoView {
    let p = summary.pension;
    if p.required_monthly <= 0.0 {
        return view! {
            <section class="card pension" aria-label=tr("Vorsorge", "Retirement")>
                <h2 class="pension__title">{tr("Noch keine Aussage zur Vorsorge", "Nothing to say about retirement yet")}</h2>
                <p class="pension__sub">
                    {tr("Trag unter «Plan» deinen Nettolohn ein. Daraus ergibt sich, wie viel du im Alter brauchst, ", "Enter your net salary under “Plan”. It shows how much you will need in old age ")}
                    {tr("und ob AHV, Pensionskasse und dein Vermögen dafür reichen.", "and whether AHV, pension fund and your wealth are enough for it.")}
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
        <Info about=tr("AHV + PK", "AHV + PK")>
            {tr("AHV ", "AHV (state pension) ")} {format_chf(pensions.ahv_monthly)} {pensions.ahv_estimated.then_some(tr(" (geschätzt)", " (estimated)"))}
            {tr(", 13-mal im Jahr · Pensionskasse ", ", 13 times a year · PK (Pensionskasse, your pension fund) ")} {format_chf(pensions.pension_fund_monthly)}
            {pensions.pension_fund_estimated.then_some(tr(" (geschätzt)", " (estimated)"))} {tr(", 12-mal im Jahr", ", 12 times a year")}
            {(pensions.pension_fund_at_retirement.round() != pensions.pension_fund_monthly.round()).then(|| trf!(
                " ({} in Franken von {pension_fund_year})", " ({} in francs of {pension_fund_year})", format_chf(pensions.pension_fund_at_retirement)))}
            {tr(". Alle Beträge in der Kaufkraft von heute.", ". All amounts in today's purchasing power.")}
            {pensions.any_estimated().then_some(tr(" Genauere Werte kannst du unter «Plan» eintragen.", " You can enter more exact values under “Plan”."))}
        </Info>
    };
    // If the wealth does not last until all pensions are paid, the figures are those of the years before.
    let short_until = p.bridge.as_ref().filter(|b| !b.is_enough).map(|b| b.until_year);
    let fund_waits = pension_fund_year > retirement_year;
    let (state, own, state_label) = match short_until {
        Some(_) if fund_waits => (0.0, p.total_monthly, tr("AHV + PK ", "AHV + PK ")),
        Some(_) => {
            let fund = fund_monthly.min(p.total_monthly);
            (
                fund,
                p.total_monthly - fund,
                if fund_estimated { tr("PK (geschätzt) ", "PK (estimated) ") } else { tr("PK ", "PK ") },
            )
        }
        None => (
            p.state_monthly,
            p.own_monthly,
            if estimated {
                tr("AHV + PK (geschätzt) ", "AHV + PK (estimated) ")
            } else {
                tr("AHV + PK ", "AHV + PK ")
            },
        ),
    };
    // Until all pensions are paid the wealth has to make up for them.
    let missing = if fund_waits {
        tr("fehlen dir AHV und zuerst auch die PK", "you have no AHV yet and at first no PK either")
    } else {
        tr("fehlt dir die AHV", "you have no AHV yet")
    };
    let bridge = p.bridge.clone().map(|b| {
        let years = if b.years == 1 { tr("1 Jahr", "1 year").to_owned() } else { trf!("{} Jahre", "{} years", b.years) };
        view! {
            <p class="muted pension__detail">
                {if b.is_enough {
                    view! {
                        {tr("Bis ", "Until ")} {b.until_year} " " {missing} {tr(". Für diese ", ". For these ")} {years} {tr(" sind ", ", ")} <strong>{format_chf(b.capital)}</strong>
                        {tr(" deines Vermögens reserviert.", " of your wealth is set aside.")}
                    }.into_any()
                } else {
                    view! {
                        {tr("Bis ", "Until ")} {b.until_year} " " {missing} {tr(". Um diese ", ". To cover these ")} {years} {tr(" zu überbrücken, bräuchtest du ", " you would need ")}
                        <strong>{format_chf(b.capital)}</strong> {tr(", so viel hast du dann nicht. Die Zahlen oben gelten für diese Zeit, danach ist es mehr.", ", which you will not have by then. The figures above are for this time; after that it is more.")}
                    }.into_any()
                }}
                <Info about=tr("Pensionierung vor 65", "Retiring before 65")>
                    {tr("Die AHV rechnet die App ab 65 ohne Kürzung. Du könntest sie ab 63 beziehen, dann ist sie lebenslang tiefer. ", "The app calculates the AHV from 65 without a reduction. You could draw it from 63, but then it is lower for life. ")}
                    {tr("Die Pensionskasse zahlt ab 58, hörst du noch früher auf, ab 60. Bis dahin ersetzt dein Vermögen die Renten; ", "The pension fund pays from 58, or from 60 if you stop even earlier. Until then your wealth replaces the pensions; ")}
                    {tr("dieses Geld rechnet die App vorsichtig ohne Rendite. Nicht eingerechnet: Bis 65 zahlst du weiter AHV-Beiträge, ", "to be careful, the app calculates this money without any return. Not included: until 65 you keep paying AHV contributions, ")}
                    {tr("auch ohne Lohn.", "even without a salary.")}
                </Info>
            </p>
        }
    });
    let closed = p.gap_closed;
    let difference = p.surplus_monthly.abs();
    let headline = if closed {
        tr("Vorsorgelücke geschlossen", "Pension gap closed").to_owned()
    } else {
        trf!("Vorsorgelücke: es fehlen {} pro Monat", "Pension gap: {} per month is missing", format_chf(difference))
    };
    let next = if closed {
        view! {
            <p class="pension__next">
                {tr("Reserve: ", "Reserve: ")} <strong>{format_chf(difference)} {tr(" pro Monat", " per month")}</strong> {tr(" mehr als nötig.", " more than needed.")}
            </p>
        }
        .into_any()
    } else {
        view! {
            <div class="pension__next">
                <p><strong>{tr("So liesse sich die Lücke schliessen", "How to close the gap")}</strong></p>
                <ul>
                    {p.extra_monthly_saving.map(|extra| view! {
                        <li>
                            <strong>{trf!("+{} pro Monat", "+{} per month", format_chf(extra))}</strong>
                            {tr(" zusätzlich sparen, ab nächstem Jahr bis zur Pensionierung (bei ", " in extra savings, from next year until retirement (at ")}
                            {format_percent(p.saving_return)} {tr(" Rendite p.a.)", " return per year)")}
                        </li>
                    })}
                    <li>
                        {tr("oder ", "or ")} <strong>{format_chf(p.missing_capital_real)}</strong>
                        {tr(" mehr Vermögen bei der Pensionierung (heutige Kaufkraft)", " more wealth at retirement (today's purchasing power)")}
                    </li>
                    <li class="muted">{tr("oder später in Pension gehen, mehr Rendite annehmen oder den Bedarf senken (unter «Plan»)", "or retire later, assume a higher return or lower what you need (under “Plan”)")}</li>
                </ul>
            </div>
        }
        .into_any()
    };
    view! {
        <section class=if closed { "card pension pension--good" } else { "card pension pension--gap" } aria-label=tr("Vorsorge", "Retirement")>
            <div class="pension__head">
                <span class="pension__icon" aria-hidden="true">{if closed { "✓" } else { "!" }}</span>
                <div class="pension__text">
                    <h2 class="pension__title">{headline}</h2>
                    <p class="pension__sub">
                        {tr("Ab ", "From ")} {retirement_year} {tr(" voraussichtlich ", ", you will probably have ")} <strong>{format_chf(p.total_monthly)}</strong>
                        {tr(" pro Monat, Bedarf ", " per month; you need ")} {format_chf(p.required_monthly)} " (" {format_percent(target_replacement_rate)}
                        {tr(" des Nettolohns). In heutiger Kaufkraft.", " of your net salary). In today's purchasing power.")}
                    </p>
                </div>
                <p class="pension__coverage">
                    <span class="pension__coverage-value">{format!("{:.0}%", (p.coverage * 100.0).floor())}</span>
                    <span class="pension__coverage-label">{tr("gedeckt", "covered")}</span>
                </p>
            </div>
            {coverage_bar(state, own, p.required_monthly)}
            <ul class="legend pension__legend">
                <li><span class="legend__swatch coverage__part--state"></span>{state_label}<strong>{format_chf(state)}</strong>{need_share(state, p.required_monthly)}{pension_detail}</li>
                <li><span class="legend__swatch coverage__part--own"></span>{tr("aus eigenem Vermögen ", "from your own wealth ")} <strong>{format_chf(own)}</strong>{need_share(own, p.required_monthly)}</li>
                {(!closed).then(|| view! {
                    <li><span class="legend__swatch coverage__part--gap"></span>{tr("Lücke ", "Gap ")} <strong>{format_chf(difference)}</strong></li>
                })}
            </ul>
            {gap.map(gap_line)}
            {bridge}
            {payout_tax_line(p.payout_tax, Some((p.pillar3a_nominal, retirement_year)))}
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
                    <span>{tr("Trag deinen Nettolohn ein, dann zeigt sich, ob die Vorsorge reicht.", "Enter your net salary to see whether you will have enough for retirement.")}</span>
                </p>
            }
            .into_any();
        }
        let coverage =
            trf!("{:.0}% des Bedarfs gedeckt", "{:.0}% of what you need is covered", (p.coverage * 100.0).floor());
        let text = if p.gap_closed {
            trf!("Vorsorgelücke geschlossen · {coverage}", "Pension gap closed · {coverage}")
        } else {
            trf!("Lücke {} pro Monat · {coverage}", "Gap {} per month · {coverage}", format_chf(-p.surplus_monthly))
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
        <section class="kpis kpis--pairs" aria-label=tr("Kennzahlen", "Key figures")>
            <article class="card kpi kpi--pair">
                {kpi_figure(
                    tr("Vermögen heute", "Wealth today").to_owned(),
                    wealth.current,
                    trf!("davon {} frei verfügbar (ohne 3a)", "of which {} freely available (without 3a)", format_percent(wealth.available_share)),
                )}
                {kpi_figure(
                    trf!("Bei Pensionierung {retirement_year}", "At retirement {retirement_year}"),
                    wealth.at_retirement_real,
                    trf!("in heutiger Kaufkraft · nominal {}", "in today's purchasing power · nominal {}", format_chf(wealth.at_retirement_nominal)),
                )}
            </article>
            <article class="card kpi kpi--pair">
                {kpi_figure(
                    tr("Nettolohn pro Monat", "Net salary per month").to_owned(),
                    savings.monthly_net_salary,
                    trf!("{} Monatslöhne · {} pro Jahr", "{} monthly salaries · {} per year", savings.salary_payments, format_chf(savings.annual_net_salary)),
                )}
                {kpi_figure(
                    trf!("Rente pro Monat ab {retirement_year}", "Pension per month from {retirement_year}"),
                    pension.total_monthly,
                    trf!("{} pro Jahr, in heutiger Kaufkraft", "{} per year, in today's purchasing power", format_chf(pension.total_annual)),
                )}
            </article>
            <article class="card kpi">
                {kpi_figure(
                    tr("Sparrate pro Monat", "Savings per month").to_owned(),
                    savings.monthly,
                    trf!("{} pro Jahr · {} des Nettolohns", "{} per year · {} of net salary", format_chf(savings.annual), format_percent(savings.rate)),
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
                <h2>{tr("Anlagen", "Investments")} <Info about=tr("Anlagen", "Investments")>{tr("Beträge in CHF. Darunter der Anteil am Total, wie im Balken.", "Amounts in CHF. Below them the share of the total, as in the bar.")}</Info></h2>
                <CaseName active />
            </div>
            <CaseSlides active slide=table />
        </section>
    }
}

/// The assets in one line each. On a phone what is saved and the price move below the name.
#[component]
pub fn AssetSummaryTable(summary: PlanSummary, retirement_year: i32, assets: Vec<Asset>) -> impl IntoView {
    let end_label = trf!("Ende {}", "End of {}", retirement_year - 1);
    let price_label = trf!("Kurs {retirement_year}", "Price {retirement_year}");
    let PlanSummary { wealth, savings, assets: rows, .. } = summary;
    let has_prices = rows.iter().any(|a| a.unit_price_at_retirement.is_some());
    let category_of = |id: &str| assets.iter().find(|a| a.id == id).map(|a| a.category.label()).unwrap_or_default();
    let mix = |share: fn(&AssetSummary) -> f64| -> Vec<_> {
        rows.iter().map(|a| (asset_color(&assets, &a.asset_id), share(a))).collect()
    };
    let bars = (wealth.current > 0.0).then(|| {
        view! {
            <div class="mixes">
                {mix_bar(tr("Heute", "Today").to_owned(), mix(|a| a.share_of_current_wealth))}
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
                            <th>{tr("Anlage", "Investment")}</th>
                            <th class="num asset-table__wide">{tr("Sparen / Monat", "Savings / month")}</th>
                            <th class="num">{tr("Heute", "Today")}</th>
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
                                                    {shown_name(&a.name).to_owned()}
                                                    {(a.name != category).then(|| view! {
                                                        <span class="cell-detail asset-table__wide">{category}</span>
                                                    })}
                                                    {(monthly > 0.0).then(|| view! {
                                                        <span class="cell-detail asset-table__narrow">
                                                            "+" {format_amount(monthly)} {tr(" / Monat", " / month")}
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
                                {tr("Total", "Total")}
                                <span class="cell-detail asset-table__narrow">"+" {format_amount(savings.monthly)} {tr(" / Monat", " / month")}</span>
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
                    <h2>{tr("Das Jahr ", "The year ")} {year} {if year == today().year { tr(" endet heute", " ends today") } else { tr(" ist vorbei", " is over") }}</h2>
                    <p class="muted">
                        {tr("Schliesse es ab: Du trägst die Stände am 31.12.", "Close it: you enter the balances on 31.12.")} {year} {tr(" ein, danach rechnet der Plan ab ", ", and then the plan continues from ")}
                        {year + 1} {tr(" weiter. Hast du die Zahlen noch nicht, hat es Zeit.", ". If you do not have the figures yet, it can wait.")}
                    </p>
                    <div>
                        <button type="button" class="button button--primary" on:click=move |_| on_close_year.run(())>
                            {tr("Jahr ", "Close the year ")} {year} {tr(" abschliessen …", " …")}
                        </button>
                    </div>
                </section>
            }
        });
        let problems = (!issues.is_empty() || !failed.is_empty()).then(|| view! {
            <section class="card checks-notice" role="status">
                <h2>{tr("Bitte prüfen", "Please check")}</h2>
                {(!issues.is_empty()).then(|| view! {
                    <p class="muted checks-notice__note">
                        {tr("Solange eine Eingabe ungültig ist, wird nichts gespeichert, und die Zahlen zeigen den letzten gültigen Stand.", "As long as an entry is not valid, nothing is saved, and the figures show the last valid state.")}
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
        <button type="button" class="button all-figures" on:click=move |_| open.set(true)>{tr("Alle Zahlen", "All figures")}</button>
        <Show when=move || open.get()>
            <Modal label=tr("Alle Zahlen", "All figures") on_close=move |()| open.set(false)>
                <div class="close-year figures stack">
                    <h2>{tr("Alle Zahlen", "All figures")}</h2>
                    {content.with_value(ViewFn::run)}
                    <div class="modal__actions">
                        <button type="button" class="button button--primary" on:click=move |_| open.set(false)>{tr("Schliessen", "Close")}</button>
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
    {tr("Beträge in CHF, Vermögen jeweils Ende Jahr. Sparen und Rendite ergeben zusammen, wie stark es sich im Jahr verändert hat; ", "Amounts in CHF, wealth at the end of each year. Savings and return together show how much it changed during the year; ")}
    {tr("eine Rendite unter null ist ein Verlust. «Ziel» ist der Anteil am Vermögen bei der Pensionierung, den du auch ohne ", "a return below zero is a loss. “Goal” is the share of the wealth at retirement that you reach even without ")}
    {tr("weitere Einzahlungen erreichst. Im ersten Jahr fehlt das Vorjahr zum Vergleich.", "paying in any more. In the first year there is no previous year to compare with.")}
    </p>
                <div class="table-scroll">
                    <table class="table projection-table">
                        <thead>
                            <tr>
                                <th class="sticky-col">{tr("Jahr", "Year")}</th>
                                <th class="num">{tr("Vermögen", "Wealth")}</th>
                                <th class="num">{tr("Sparen", "Savings")}</th>
                                <th class="num">{tr("Rendite", "Return")}</th>
                                <th class="num">{tr("Ziel", "Goal")}</th>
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
                <h3>{tr("Pro Anlage", "Per investment")}</h3>
                <p class="muted">{tr("Ohne den Notgroschen. Im Vermögen oben ist er enthalten.", "Without the emergency fund. It is included in the wealth above.")}</p>
                    <div class="table-scroll">
                        <table class="table projection-table">
                            <thead>
                                <tr>
                                    <th class="sticky-col">{tr("Jahr", "Year")}</th>
                                    {names.into_iter().map(|a| view! { <th class="num">{shown_name(&a.name).to_owned()}</th> }).collect_view()}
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
                    <span class="cell-detail asset-table__narrow">{tr("Annahme ", "Assumed ")} {format_percent(e)}</span>
                })}
            </td>
            <td class="num asset-table__wide">{expected.map(format_percent).unwrap_or_default()}</td>
            <td class="num" class:negative=summary.total_gain < 0.0>
                {format_signed_amount(summary.total_gain)}
                <span class="cell-detail asset-table__narrow">{tr("eingezahlt ", "paid in ")} {format_amount(summary.total_contributions)}</span>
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

/// Actual returns per asset and year, computed from the recorded history. `shown` is the
/// investment chosen in the chart.
#[component]
pub fn ReturnsView(performance: Performance, shown: RwSignal<Option<String>>) -> impl IntoView {
    let charts = view! {
        <YearlyReturns performance=performance.clone() shown />
        <AgainstAssumption assets=performance.assets.clone() />
    };
    let Performance { evaluated_years, running_year, assets, total } = performance;
    // Framed green or red by the gain over all years.
    let (gained, lost) = (total.total_gain > 0.0, total.total_gain < 0.0);
    let year_label = move |year: i32| {
        if Some(year) == running_year { trf!("{year} bisher", "{year} so far") } else { year.to_string() }
    };
    let body = if evaluated_years.is_empty() {
        view! {
            <p class="banner">
                {tr("Für die Rendite braucht es den Stand am Ende des letzten Jahres oder zwei aufeinanderfolgende Jahre in der Historie: ", "To calculate the return, the app needs the balance at the end of last year or two years in a row in the history: ")}
                {tr("der Endstand des Vorjahres ist der Anfangsstand. Erfasse sie unten in der Historie ", "the final balance of the previous year is the starting balance. Enter them in the history below, ")}
                {tr("mit Stand und eingezahltem Betrag.", "with the balance and the amount paid in.")}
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
                    .filter_map(|a| Some((shown_name(&a.name).to_owned(), a.summary.years.get(i).filter(held)?)))
                    .collect();
                year_block(year_label(*year), total.years.get(i), results)
            })
            .collect_view();
        view! {
            {charts}
            <h3>{tr("Jahre in Zahlen", "Years in figures")}</h3>
            <ul class="year-returns">{year_blocks}</ul>
            <div class="table-scroll returns-wide">
                <table class="table returns-table">
                    <thead>
                        <tr>
                            <th>{tr("Jahr", "Year")}</th>
                            {assets.iter().map(|a| view! { <th class="num">{shown_name(&a.name).to_owned()}</th> }).collect_view()}
                            <th class="num">{tr("Total", "Total")}</th>
                        </tr>
                    </thead>
                    <tbody>{year_rows}</tbody>
                </table>
            </div>
            <h3>{tr("Zusammenfassung ", "Summary ")} {range}</h3>
            <div class="table-scroll">
                <table class="table asset-table">
                    <thead>
                        <tr>
                            <th>{tr("Anlage", "Investment")}</th>
                            <th class="num">{tr("Ø Rendite p.a.", "Ø return per year")}</th>
                            <th class="num asset-table__wide">{tr("Annahme", "Assumed")}</th>
                            <th class="num">{tr("Gewinn", "Gain")}</th>
                            <th class="num asset-table__wide">{tr("Eingezahlt", "Paid in")}</th>
                        </tr>
                    </thead>
                    <tbody>
                        {assets.iter().map(|a| summary_row(shown_name(&a.name).to_owned(), &a.summary, Some(a.expected_return))).collect_view()}
                        {summary_row(tr("Total", "Total").to_owned(), &total, None)}
                    </tbody>
                </table>
            </div>
        }
        .into_any()
    };

    view! {
        <section class="card" class:card--gain=gained class:card--loss=lost>
            <h2>{tr("Rendite", "Return")} <Info about=tr("Rendite", "Return")>
                {tr("Erzielte Rendite aus der Historie, Beträge in CHF: Gewinn = Endstand − Anfangsstand − Einzahlungen, geteilt durch ", "Actual return from the history, amounts in CHF: gain = final balance − starting balance − payments in, divided by ")}
                {tr("Anfangsstand plus etwa die halben Einzahlungen (sie fliessen übers Jahr verteilt; mit Einzahlungstag genauer ", "the starting balance plus about half of the payments in (they are spread over the year; with a day of payment they are weighted more ")}
                {tr("gewichtet). Der Durchschnitt verkettet die ", "exactly). The average links the ")}
                {tr("Jahresrenditen und ist damit unabhängig von der Höhe der Einzahlungen. Das laufende Jahr zählt mit den heutigen ", "returns of the years, so it does not depend on how much you paid in. The current year counts with today's ")}
                {tr("Ständen aus «Plan» und den geplanten Sparraten bis jetzt (diesen Monat ab dem Einzahlungstag); in den Durchschnitt kommt es erst, wenn es ", "balances from “Plan” and the planned savings so far (this month from the day of payment on); it only becomes part of the average once it ")}
                {tr("abgeschlossen ist. Der Rahmen ist grün bei Gewinn über alle Jahre und rot bei Verlust.", "is closed. The frame is green for a gain over all years and red for a loss.")}
            </Info></h2>
            {body}
        </section>
    }
}
