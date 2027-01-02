//! «Die Fälle pro Anlage» under «Projektion»: what each asset is worth at retirement in every case,
//! and how much more that is than with saving only.

use finanzapp_core::{
    AssetCases, AssetCategory, FinancialPlan, PlanEvaluation, Scenario, asset_cases, more_than_saving, shown_name,
};
use leptos::prelude::*;
use spaces_core::lang::tr;
use spaces_core::trf;

use super::info::Info;
use super::scenarios::short_name;
use crate::browser::{format_amount, format_percent, today};

#[component]
pub fn AssetCasesCard(
    #[prop(into)] evaluated: Signal<(FinancialPlan, PlanEvaluation)>,
    /// The case chosen above the page: its column stands out.
    active: RwSignal<usize>,
) -> impl IntoView {
    move || {
        let (assets, year) =
            evaluated.with(|(plan, _)| (asset_cases(plan, today()), plan.assumptions.retirement_year()));
        if assets.is_empty() {
            return None;
        }
        let title = tr("Die Fälle pro Anlage", "The cases by investment");
        let cells = move |amounts: [f64; Scenario::CASES.len()], compared: bool| {
            amounts
                .into_iter()
                .zip(more_than_saving(amounts))
                .enumerate()
                .map(|(case, (amount, more))| {
                    // Nothing to say about the same amount.
                    let more = more.map(|more| (more * 100.0).round()).filter(|more| compared && *more != 0.0);
                    view! {
                        <td class="num" class:strong=move || active.get() == case>
                            {format_amount((amount / 1000.0).round())}
                            {more.map(|more| view! {
                                <span class="cell-detail" class:shift--enough={more > 0.0} class:shift--short={more < 0.0}>
                                    {if more > 0.0 { "+" } else { "−" }} {format_amount(more.abs())} "%"
                                </span>
                            })}
                        </td>
                    }
                })
                .collect_view()
        };
        let total = (assets.len() > 1).then(|| {
            let sums = std::array::from_fn(|case| assets.iter().map(|asset| asset.at_retirement[case]).sum());
            view! { <tfoot><tr><td>{tr("Zusammen", "Together")}</td> {cells(sums, true)}</tr></tfoot> }
        });
        let rows = assets
            .into_iter()
            .map(|AssetCases { name, category, net_return, at_retirement }| {
                view! {
                    <tr>
                        <td>{shown_name(&name).to_owned()} <span class="cell-detail">{format_percent(net_return)}</span></td>
                        // The emergency fund is saved already.
                        {cells(at_retirement, category != AssetCategory::Cash)}
                    </tr>
                }
            })
            .collect_view();
        Some(view! {
            <section class="card">
                <div class="chart-head"><h2>{title} <Info about=title>
                    {tr("Dieselben vier Fälle wie im Umschalter oben, mit jedes Jahr gleicher Rendite. Unter dem Namen steht deine erwartete Rendite pro Jahr nach Kosten, sie gilt für Base. ", "The same four cases as in the switch above, with the same return every year. Below the name is your expected return per year after costs, it applies to base. ")}
                    {tr("Die Prozente unter den Beträgen sagen, wie viel mehr oder weniger du am Schluss hast, als wenn du dasselbe Geld nur sparst: +50% heisst anderthalbmal so viel. Das gilt über die ganze Zeit, nicht pro Jahr. ", "The percentages below the amounts say how much more or less you have at the end than if you only save the same money: +50% means one and a half times as much. This is over the whole time, not per year. ")}
                    {tr("Deine monatlichen Sparbeträge sind dabei. Vor der Steuer auf die Säule 3a. Das ist eine Modellrechnung, keine Vorhersage.", "Your monthly savings are included. Before the tax on the pillar 3a. This is a model calculation, not a prediction.")}
                </Info></h2></div>
                <p class="likely__text">
                    {trf!("Was jede Anlage Ende {} wert ist, in 1000 Franken (nominal), und wie viel mehr das ist als mit Sparen:", "What each investment is worth at the end of {}, in 1000 francs (nominal), and how much more that is than with saving:", year - 1)}
                </p>
                <div class="table-scroll">
                    <table class="table shift-table asset-cases">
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
