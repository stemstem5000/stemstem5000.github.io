//! «Rendite und Schwankung» under «Risiko»: what the ups and downs do to each asset, next to
//! the base case.

use finanzapp_core::{FinancialPlan, PlanEvaluation, asset_spreads, shown_name};
use leptos::prelude::*;
use spaces_core::lang::tr;
use spaces_core::trf;

use super::info::Info;
use crate::browser::{format_amount, format_percent, format_whole_percent, today};

#[component]
pub fn AssetSpreadCard(
    #[prop(into)] evaluated: Signal<(FinancialPlan, PlanEvaluation)>,
    runs: RwSignal<usize>,
) -> impl IntoView {
    move || {
        runs.track();
        let (assets, year) =
            evaluated.with(|(plan, _)| (asset_spreads(plan, today()), plan.assumptions.retirement_year()));
        if assets.is_empty() {
            return None;
        }
        let title = tr("Rendite und Schwankung", "Return and ups and downs");
        let thousands = |amount: f64| format_amount((amount / 1000.0).round());
        let rows = assets
            .into_iter()
            .map(|asset| {
                view! {
                    <tr>
                        <td>
                            {shown_name(&asset.name).to_owned()}
                            <span class="cell-detail">
                                {trf!("{} Rendite, ±{}", "{} return, ±{}", format_percent(asset.expected_return), format_whole_percent(asset.risk.volatility()))}
                            </span>
                        </td>
                        <td class="num">{thousands(asset.range.low)}</td>
                        <td class="num"><strong>{thousands(asset.base)}</strong></td>
                        <td class="num">{thousands(asset.range.high)}</td>
                    </tr>
                }
            })
            .collect_view();
        Some(view! {
            <section class="card">
                <h2>{title} <Info about=title>
                    {tr("Base: Deine erwartete Rendite im Schnitt bis zur Pensionierung, zum Beispiel aus Prognosen von Banken. ", "Base: your expected return on average until retirement, for example from forecasts of banks. ")}
                    {tr("Schwankung heisst nicht weniger Rendite, sondern weniger Gewissheit: Je 1 von 10 Verläufen endet noch tiefer als «Schlecht» oder noch höher als «Gut». ", "Ups and downs do not mean less return but less certainty: 1 in 10 courses each ends even lower than “Bad” or even higher than “Good”. ")}
                    {tr("Deine monatlichen Sparbeträge sind dabei, in Jahresschritten. Vor Steuern. Das ist eine Modellrechnung, keine Vorhersage.", "Your monthly savings are included, in yearly steps. Before taxes. This is a model calculation, not a prediction.")}
                </Info></h2>
                <p class="likely__text">
                    {trf!("Was aus deinem Stand und deinen Sparbeträgen bis zur Pensionierung {year} wird, in 1000 Franken und heutiger Kaufkraft:", "What becomes of your balance and your savings until retirement in {year}, in 1000 francs and today's purchasing power:")}
                </p>
                <div class="table-scroll">
                    <table class="table shift-table">
                        <thead>
                            <tr>
                                <th>{tr("Anlage", "Investment")}</th>
                                <th class="num">{tr("Schlecht", "Bad")}</th>
                                <th class="num">"Base"</th>
                                <th class="num">{tr("Gut", "Good")}</th>
                            </tr>
                        </thead>
                        <tbody>{rows}</tbody>
                    </table>
                </div>
                <p class="muted likely__note">{tr("Regelmässig sparen hilft: Du kaufst in guten und in schlechten Jahren und hängst nicht an einem einzigen Einstiegspreis. Was schon angelegt ist, schwankt trotzdem voll mit.", "Saving regularly helps: you buy in good and in bad years and do not depend on a single entry price. What is invested already still goes up and down fully.")}</p>
            </section>
        })
    }
}
