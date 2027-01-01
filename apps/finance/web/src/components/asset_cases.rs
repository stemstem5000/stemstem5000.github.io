//! «Die Fälle pro Anlage» under «Risiko»: what each asset is worth at retirement in every case.

use finanzapp_core::{AssetCases, FinancialPlan, PlanEvaluation, Scenario, asset_cases, shown_name};
use leptos::prelude::*;
use spaces_core::lang::tr;
use spaces_core::trf;

use super::info::Info;
use super::scenarios::short_name;
use crate::browser::{format_amount, format_percent, format_whole_percent, today};

#[component]
pub fn AssetCasesCard(#[prop(into)] evaluated: Signal<(FinancialPlan, PlanEvaluation)>) -> impl IntoView {
    move || {
        let (assets, year) =
            evaluated.with(|(plan, _)| (asset_cases(plan, today()), plan.assumptions.retirement_year()));
        if assets.is_empty() {
            return None;
        }
        let title = tr("Die Fälle pro Anlage", "The cases by investment");
        let cells = |amounts: [f64; Scenario::CASES.len()]| {
            let cell = |(case, amount): (Scenario, f64)| {
                let amount = format_amount((amount / 1000.0).round());
                view! { <td class="num">{if case == Scenario::Base { view! { <strong>{amount}</strong> }.into_any() } else { amount.into_any() }}</td> }
            };
            Scenario::CASES.into_iter().zip(amounts).map(cell).collect_view()
        };
        let total = (assets.len() > 1).then(|| {
            let sums = std::array::from_fn(|case| assets.iter().map(|asset| asset.at_retirement[case]).sum());
            view! { <tfoot><tr><td>{tr("Zusammen", "Together")}</td> {cells(sums)}</tr></tfoot> }
        });
        let rows = assets
            .into_iter()
            .map(|AssetCases { name, risk, net_return, at_retirement }| {
                let (expected, volatility) = (format_percent(net_return), risk.volatility());
                let detail = if volatility > 0.0 {
                    format!("{expected}, ±{}", format_whole_percent(volatility))
                } else {
                    expected
                };
                view! {
                    <tr>
                        <td>{shown_name(&name).to_owned()} <span class="cell-detail">{detail}</span></td>
                        {cells(at_retirement)}
                    </tr>
                }
            })
            .collect_view();
        Some(view! {
            <section class="card">
                <h2>{title} <Info about=title>
                    {tr("Dieselben vier Fälle wie auf der Übersicht, mit jedes Jahr gleicher Rendite. Base: deine erwartete Rendite nach Kosten, zum Beispiel aus Prognosen von Banken. ", "The same four cases as on the overview, with the same return every year. Base: your expected return after costs, for example from forecasts of banks. ")}
                    {tr("Unter dem Namen stehen diese Rendite und wie stark die Anlage pro Jahr schwankt. Die Schwankung steckt in der Kurve oben, nicht in dieser Tabelle. ", "Below the name are this return and how much the investment goes up and down per year. The ups and downs are in the curve above, not in this table. ")}
                    {tr("Deine monatlichen Sparbeträge sind dabei. Vor der Steuer auf die Säule 3a. Das ist eine Modellrechnung, keine Vorhersage.", "Your monthly savings are included. Before the tax on the Säule 3a. This is a model calculation, not a prediction.")}
                </Info></h2>
                <p class="likely__text">
                    {trf!("Was jede Anlage bei der Pensionierung {year} wert ist, in 1000 Franken und heutiger Kaufkraft:", "What each investment is worth at retirement in {year}, in 1000 francs and today's purchasing power:")}
                </p>
                <div class="table-scroll">
                    <table class="table shift-table">
                        <thead>
                            <tr>
                                <th>{tr("Anlage", "Investment")}</th>
                                {Scenario::CASES.map(|case| view! { <th class="num">{short_name(case)}</th> }).collect_view()}
                            </tr>
                        </thead>
                        <tbody>{rows}</tbody>
                        {total}
                    </table>
                </div>
            </section>
        })
    }
}
