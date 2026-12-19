//! Key figures, the category table and the checks.

use budget_core::{BudgetSummary, CategorySummary, CheckResult, ValidationIssue};
use leptos::prelude::*;

use crate::browser::{format_chf, format_percent};

/// Categorical slots in fixed order: colour follows the category's position, never its size.
const SERIES_VARS: [&str; 8] =
    ["--series-1", "--series-2", "--series-3", "--series-4", "--series-5", "--series-6", "--series-7", "--series-8"];

pub fn category_color(index: usize) -> String {
    format!("var({})", SERIES_VARS[index % SERIES_VARS.len()])
}

#[component]
pub fn StatusIcon(passed: bool) -> impl IntoView {
    view! {
        <span class="status-icon" class:status-icon--good=passed class:status-icon--critical=!passed aria-hidden="true">
            {if passed { "✓" } else { "!" }}
        </span>
    }
}

struct Tile {
    label: &'static str,
    value: String,
    detail: String,
    tone: Option<&'static str>,
}

fn tiles_for(s: &BudgetSummary) -> [Tile; 3] {
    [
        Tile {
            label: "Einkommen / Monat",
            value: format_chf(s.income),
            detail: format!("{} pro Jahr", format_chf(s.income * 12.0)),
            tone: None,
        },
        Tile {
            label: "Verteilt",
            value: format_chf(s.expenses),
            detail: format!("{} vom Einkommen · {} Kategorien", format_percent(s.assigned_share), s.categories.len()),
            tone: None,
        },
        if s.unassigned >= 0.0 {
            Tile {
                label: "Nicht verteilt",
                value: format_chf(s.unassigned),
                detail: if s.unassigned == 0.0 { "Jeder Franken hat eine Aufgabe" } else { "Noch frei verfügbar" }
                    .to_owned(),
                tone: Some("good"),
            }
        } else {
            Tile {
                label: "Fehlbetrag",
                value: format_chf(-s.unassigned),
                detail: "Mehr verteilt als eingenommen".to_owned(),
                tone: Some("critical"),
            }
        },
    ]
}

#[component]
pub fn KpiTiles(#[prop(into)] summary: Signal<BudgetSummary>, #[prop(optional)] compact: bool) -> impl IntoView {
    view! {
        <section class="kpis" class:kpis--compact=compact aria-label="Kennzahlen">
            {move || summary.with(tiles_for).into_iter().map(|tile| {
                let class = match tile.tone {
                    Some(tone) => format!("kpi__value kpi__value--{tone}"),
                    None => "kpi__value".to_owned(),
                };
                view! {
                    <article class="card kpi">
                        <h3 class="kpi__label">{tile.label}</h3>
                        <p class=class>{tile.value}</p>
                        <p class="kpi__detail">{tile.detail}</p>
                    </article>
                }
            }).collect_view()}
        </section>
    }
}

fn category_rows(category: CategorySummary, color: String, bar_share: f64) -> impl IntoView {
    let items = category
        .items
        .into_iter()
        .map(|item| {
            view! {
                <tr class="row--item">
                    <td>{item.name}</td>
                    <td class="num">{format_chf(item.amount)}</td>
                    <td class="num">{format_percent(item.share_of_income)}</td>
                    <td></td>
                </tr>
            }
        })
        .collect_view();
    view! {
        <tr class="row--category">
            <td>
                <span class="legend__swatch legend__swatch--inline" style:background=color.clone() aria-hidden="true"></span>
                {category.name}
            </td>
            <td class="num strong">{format_chf(category.total)}</td>
            <td class="num">{format_percent(category.share_of_income)}</td>
            <td class="share-col">
                <span class="share-bar" style:width=format!("{}%", bar_share * 100.0) style:background=color></span>
            </td>
        </tr>
        {items}
    }
}

/// Categories and their items with amount and share of income.
#[component]
pub fn CategoryTable(#[prop(into)] summary: Signal<BudgetSummary>) -> impl IntoView {
    let body = move || {
        let s = summary.get();
        // Bars are scaled to the largest category so differences stay visible.
        let largest = s.categories.iter().map(|c| c.total).fold(0.0, f64::max);
        let income_share =
            |amount: f64| if s.income > 0.0 { format_percent(amount / s.income) } else { "–".to_owned() };
        let rest = (s.unassigned != 0.0).then(|| {
            let deficit = s.unassigned < 0.0;
            view! {
                <tr class=if deficit { "row--deficit" } else { "row--unassigned" }>
                    <td>{if deficit { "Fehlbetrag" } else { "Nicht verteilt" }}</td>
                    <td class="num">{format_chf(s.unassigned)}</td>
                    <td class="num">{income_share(s.unassigned)}</td>
                    <td></td>
                </tr>
            }
        });
        let total = view! {
            <tr>
                <td class="strong">"Einkommen"</td>
                <td class="num strong">{format_chf(s.income)}</td>
                <td class="num strong">{income_share(s.income)}</td>
                <td></td>
            </tr>
        };
        let rows = s
            .categories
            .iter()
            .cloned()
            .enumerate()
            .map(|(index, category)| {
                let bar = if largest > 0.0 { category.total / largest } else { 0.0 };
                category_rows(category, category_color(index), bar)
            })
            .collect_view();
        view! {
            <tbody>{rows}{rest}</tbody>
            <tfoot>{total}</tfoot>
        }
    };
    view! {
        <section class="card">
            <h2>"Kategorien"</h2>
            <p class="muted">"Beträge pro Monat und Anteil am Einkommen"</p>
            <div class="table-scroll">
                <table class="table">
                    <thead>
                        <tr>
                            <th>"Kategorie / Position"</th>
                            <th class="num">"Betrag"</th>
                            <th class="num">"Anteil"</th>
                            <th class="share-col" aria-hidden="true"></th>
                        </tr>
                    </thead>
                    {body}
                </table>
            </div>
        </section>
    }
}

/// Says nothing while every check passes. Otherwise a notice with only the
/// invalid inputs and the failed checks: they matter only when something is off.
#[component]
pub fn ChecksPanel(
    #[prop(into)] checks: Signal<Vec<CheckResult>>,
    #[prop(into)] issues: Signal<Vec<ValidationIssue>>,
) -> impl IntoView {
    move || {
        let issues = issues.get();
        let failed: Vec<_> = checks.get().into_iter().filter(|check| !check.passed).collect();
        (!issues.is_empty() || !failed.is_empty()).then(|| view! {
            <section class="card checks-notice" role="status">
                <h2>"Bitte prüfen"</h2>
                <ul class="checks">
                    {issues.into_iter().map(|issue| view! {
                        <li class="check">
                            <StatusIcon passed=false />
                            <span><strong>"Ungültige Eingabe"</strong> " " <code>{issue.path}</code> ": " {issue.message}</span>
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
        })
    }
}
