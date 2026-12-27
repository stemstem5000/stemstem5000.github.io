//! Whether the budget fits, the category table and the checks.

use budget_core::{BudgetSummary, CategorySummary, CheckResult, MONTHS, ReservedIncome};
use leptos::prelude::*;
use spaces_core::lang::tr;
use spaces_core::trf;
use spaces_web::components::info::Info;
use spaces_web::tabs::slide_marker;

use crate::browser::{format_amount, format_chf, format_percent, load_setting, store_setting};

/// Whether the overview shows a month or a whole year.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Period {
    #[default]
    Month,
    Year,
}

impl Period {
    fn all() -> [(Self, &'static str); 2] {
        [(Self::Month, tr("Pro Monat", "Per month")), (Self::Year, tr("Pro Jahr", "Per year"))]
    }

    fn per(self) -> &'static str {
        match self {
            Self::Month => tr("pro Monat", "per month"),
            Self::Year => tr("pro Jahr", "per year"),
        }
    }
}

/// Only a display preference, so it is kept in the browser rather than in the budget.
const PERIOD_KEY: &str = "budget-app:period";

pub fn load_period() -> Period {
    if load_setting(PERIOD_KEY).as_deref() == Some("year") { Period::Year } else { Period::Month }
}

#[component]
pub fn PeriodSwitch(period: RwSignal<Period>) -> impl IntoView {
    let row = NodeRef::<leptos::html::Div>::new();
    slide_marker(move || row.get().map(Into::into), move || period.track());
    let choose = move |p: Period| {
        period.set(p);
        store_setting(PERIOD_KEY, if p == Period::Year { "year" } else { "month" });
    };
    view! {
        <div class="tabs tabs--period" role="radiogroup" aria-label=tr("Zeitraum", "Period") node_ref=row>
            {Period::all().into_iter().map(|(id, label)| view! {
                <button type="button" role="radio" aria-checked=move || (period.get() == id).to_string()
                    class="tab" class:tab--active=move || period.get() == id on:click=move |_| choose(id)>
                    {label}
                </button>
            }).collect_view()}
        </div>
    }
}

/// Which income is set aside and therefore not in the monthly figures, if any.
pub fn reserved_note(reserved: &[ReservedIncome]) -> Option<String> {
    let entries: Vec<String> = reserved
        .iter()
        .filter(|r| r.amount > 0.0)
        .map(|r| {
            let purpose = if r.purpose.is_empty() { String::new() } else { trf!(" für {}", " for {}", r.purpose) };
            trf!(
                "{} ({} im Jahr, reserviert{purpose})",
                "{} ({} per year, reserved{purpose})",
                r.name,
                format_chf(r.amount)
            )
        })
        .collect();
    (!entries.is_empty()).then(|| trf!("Nicht eingerechnet: {}.", "Not included: {}.", entries.join(", ")))
}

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

/// Checks that are the budget's result rather than a fault: [`BudgetStatus`] shows them.
const STATUS_CHECKS: [&str; 2] = ["income", "within-budget"];

/// The bar of [`BudgetStatus`]: one segment per category on the scale of the income,
/// a marker at the income, and what is spent beyond it hatched.
fn budget_bar(s: &BudgetSummary) -> impl IntoView {
    let scale = s.income.max(s.expenses).max(1.0);
    let pct = |v: f64| format!("{:.2}%", (v.max(0.0) / scale * 100.0).min(100.0));
    let segments = s
        .categories
        .iter()
        .enumerate()
        .filter(|(_, c)| c.total > 0.0)
        .map(|(index, c)| {
            view! { <span class="budget-bar__part" style:width=pct(c.total) style:background=category_color(index)
            title=format!("{}: {}", c.name, format_chf(c.total))></span> }
        })
        .collect_view();
    let over = (s.unassigned < 0.0).then(|| {
        view! { <span class="budget-bar__over" style:left=pct(s.income) style:width=pct(-s.unassigned)></span> }
    });
    let marker_at_end = s.income / scale > 0.85;
    view! {
        <div class="budget-bar" aria-hidden="true">
            <div class="budget-bar__track">{segments}</div>
            {over}
            <span class="budget-bar__marker" class:budget-bar__marker--end=marker_at_end style:left=pct(s.income)>
                <span class="budget-bar__marker-label">{tr("Einkommen", "Income")}</span>
            </span>
        </div>
    }
}

/// The answer to «geht das Budget auf?» first, with how much is left or missing.
/// `compact` leaves out the advice, for the column beside the inputs, which are per month.
#[component]
pub fn BudgetStatus(
    #[prop(into)] summary: Signal<BudgetSummary>,
    #[prop(into, optional)] period: Signal<Period>,
    /// Income that is not in the monthly figures.
    #[prop(into)]
    reserved: Signal<Vec<ReservedIncome>>,
    #[prop(optional)] compact: bool,
) -> impl IntoView {
    move || {
        let s = summary.get();
        let per = period.get().per();
        let yearly = period.get() == Period::Year;
        if s.income <= 0.0 {
            return view! {
                <section class="card budget-status budget-status--empty" class:budget-status--compact=compact aria-label=tr("Budget", "Budget")>
                    <div class="budget-status__head">
                        <span class="budget-status__icon" aria-hidden="true">"?"</span>
                        <div class="budget-status__text">
                            <h2 class="budget-status__title">{tr("Noch kein Einkommen erfasst", "No income entered yet")}</h2>
                            <p class="budget-status__sub">{tr("Trag unter «Plan» ein, was pro Monat hereinkommt.", "Enter what you earn per month under “Plan”.")}</p>
                        </div>
                    </div>
                </section>
            }
            .into_any();
        }
        let fits = s.unassigned >= 0.0;
        let headline = if !fits {
            trf!("Budget geht nicht auf: {} fehlen", "Budget does not add up: {} short", format_chf(-s.unassigned))
        } else if s.unassigned == 0.0 {
            tr("Budget geht auf: jeder Franken verteilt", "Budget adds up: every franc allocated").to_owned()
        } else {
            trf!("Budget geht auf: {} noch frei", "Budget adds up: {} left", format_chf(s.unassigned))
        };
        let count = s.categories.len();
        let sub = trf!(
            "Einkommen {} {per}, verteilt {} auf {count} {}.",
            "Income {} {per}, {} allocated to {count} {}.",
            format_chf(s.income),
            format_chf(s.expenses),
            if count == 1 { tr("Kategorie", "category") } else { tr("Kategorien", "categories") }
        );
        let advice = (!compact).then(|| {
            if fits {
                (s.unassigned > 0.0).then(|| view! {
                    <p class="budget-status__next">
                        <strong>{format_chf(s.unassigned)}</strong> {format!(" {per} (")}
                        {if yearly {
                            trf!("{} im Monat", "{} per month", format_chf(s.unassigned / MONTHS))
                        } else {
                            trf!("{} im Jahr", "{} per year", format_chf(s.unassigned * MONTHS))
                        }}
                        {tr(") haben noch keine Aufgabe – z. B. Sparen oder eine Rückstellung.", ") have no job yet – e.g. saving or reserves.")}
                    </p>
                }.into_any())
            } else {
                let mut largest: Vec<_> = s.categories.iter().filter(|c| c.total > 0.0).collect();
                largest.sort_by(|a, b| b.total.total_cmp(&a.total));
                let largest = largest
                    .into_iter()
                    .take(3)
                    .map(|c| format!("{} {}", c.name, format_chf(c.total)))
                    .collect::<Vec<_>>()
                    .join(" · ");
                Some(view! {
                    <div class="budget-status__next">
                        <p>
                            {tr("Damit es aufgeht, ", "To make it add up, allocate ")} <strong>{format_chf(-s.unassigned)} {format!(" {per}")}</strong> {tr(" weniger verteilen (", " less (")}
                            {format_percent(-s.unassigned / s.expenses)} {tr(" der Ausgaben) oder das Einkommen erhöhen.", " of your spending) or increase your income.")}
                        </p>
                        <p class="muted">{tr("Grösste Kategorien: ", "Largest categories: ")} {largest}</p>
                    </div>
                }.into_any())
            }
        });
        let note = if yearly { None } else { reserved.with(|r| reserved_note(r)) };
        view! {
            <section class=if fits { "card budget-status budget-status--good" } else { "card budget-status budget-status--gap" }
                class:budget-status--compact=compact aria-label=tr("Budget", "Budget")>
                <div class="budget-status__head">
                    <span class="budget-status__icon" aria-hidden="true">{if fits { "✓" } else { "!" }}</span>
                    <div class="budget-status__text">
                        <h2 class="budget-status__title">{headline}</h2>
                        <p class="budget-status__sub">{sub}</p>
                        {note.map(|note| view! { <p class="budget-status__sub">{note}</p> })}
                    </div>
                    <p class="budget-status__share">
                        <span class="budget-status__share-value">{format!("{:.0}%", (s.assigned_share * 100.0).round())}</span>
                        <span class="budget-status__share-label">{tr("verteilt", "allocated")}</span>
                    </p>
                </div>
                {budget_bar(&s)}
                {advice}
            </section>
        }
        .into_any()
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
                    <td class="num">{format_amount(item.amount)}</td>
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
            <td class="num strong">{format_amount(category.total)}</td>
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
pub fn CategoryTable(
    #[prop(into)] summary: Signal<BudgetSummary>,
    #[prop(into)] period: Signal<Period>,
) -> impl IntoView {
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
                    <td>{if deficit { tr("Fehlbetrag", "Shortfall") } else { tr("Nicht verteilt", "Not allocated") }}</td>
                    <td class="num">{format_amount(s.unassigned)}</td>
                    <td class="num">{income_share(s.unassigned)}</td>
                    <td></td>
                </tr>
            }
        });
        let total = view! {
            <tr>
                <td class="strong">{tr("Einkommen", "Income")}</td>
                <td class="num strong">{format_amount(s.income)}</td>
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
            <h2>{tr("Kategorien", "Categories")} <Info about=tr("Kategorien", "Categories")>{tr("Beträge in CHF und Anteil am Einkommen, für den Zeitraum, den du oben gewählt hast.", "Amounts in CHF and as a share of your income, for the period you chose above.")}</Info></h2>
            <div class="table-scroll">
                <table class="table">
                    <thead>
                        <tr>
                            <th>{tr("Kategorie / Position", "Category / item")}</th>
                            <th class="num">{move || format!("CHF {}", period.get().per())}</th>
                            <th class="num">{tr("Anteil", "Share")}</th>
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
    /// Where each problem is, in words, and what it is.
    #[prop(into)]
    issues: Signal<Vec<(String, String)>>,
) -> impl IntoView {
    move || {
        let issues = issues.get();
        let failed: Vec<_> =
            checks.get().into_iter().filter(|check| !check.passed && !STATUS_CHECKS.contains(&check.id)).collect();
        (!issues.is_empty() || !failed.is_empty()).then(|| view! {
            <section class="card checks-notice" role="status">
                <h2>{tr("Bitte prüfen", "Please check")}</h2>
                <ul class="checks">
                    {issues.into_iter().map(|(place, message)| view! {
                        <li class="check">
                            <StatusIcon passed=false />
                            <span><strong>{place}</strong> ": " {message}</span>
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
