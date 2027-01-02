//! The plan being edited, as the inputs and the figures see it, whether it
//! lives in a file on this device or online in an encrypted space.

use finanzapp_core::market::coin_of;
use finanzapp_core::{FinancialPlan, ValidationIssue, ValidationResult, evaluate_plan, validate_plan};
use leptos::prelude::*;
use leptos::task::spawn_local;
use std::collections::{HashMap, HashSet};

use crate::browser::{fetch_coin_price, today};
use crate::components::wealth_chart::BASE;
use crate::editor::Evaluated;

#[derive(Clone, Copy)]
pub struct PlanDraft {
    pub draft: RwSignal<FinancialPlan>,
    pub validation: Memo<ValidationResult>,
    pub issues: Memo<Vec<ValidationIssue>>,
    /// While the draft is invalid, the figures of the last valid state.
    pub evaluated: Memo<Evaluated>,
    /// Whether the year-end closing dialog is open.
    pub closing_year: RwSignal<bool>,
    /// The case shown under «Übersicht» and «Projektion», as its position in [`finanzapp_core::Scenario::CASES`].
    pub case: RwSignal<usize>,
    /// A field to lead to, by its validation path.
    pub show_field: RwSignal<Option<String>>,
    /// Today's prices of the coins in the plan, by symbol. Not part of the plan: asking for them changes nothing in it.
    pub prices: RwSignal<HashMap<&'static str, f64>>,
}

impl PlanDraft {
    /// `fallback` is shown until the draft is valid for the first time.
    pub fn new(draft: RwSignal<FinancialPlan>, fallback: FinancialPlan) -> Self {
        let validation: Memo<ValidationResult> = Memo::new(move |_| draft.with(validate_plan));
        let issues = Memo::new(move |_| validation.with(|r| r.as_ref().err().cloned().unwrap_or_default()));
        let prices = coin_prices(draft);
        let evaluated = Memo::new(move |previous: Option<&Evaluated>| match validation.get() {
            Ok(mut plan) => {
                prices.with(|prices| {
                    for asset in &mut plan.assets {
                        let price = coin_of(&asset.name).and_then(|coin| prices.get(coin));
                        asset.unit_price = price.copied().or(asset.unit_price);
                    }
                });
                let evaluation = evaluate_plan(&plan, today());
                (plan, evaluation)
            }
            Err(_) => previous.cloned().unwrap_or_else(|| {
                let evaluation = evaluate_plan(&fallback, today());
                (fallback.clone(), evaluation)
            }),
        });
        PlanDraft {
            draft,
            validation,
            issues,
            evaluated,
            closing_year: RwSignal::new(false),
            case: RwSignal::new(BASE),
            show_field: RwSignal::new(None),
            prices,
        }
    }
}

/// Asks once for the price of every coin in the plan, also of one that is added later. Without an
/// answer the price just does not show; the next time the plan is opened it is asked for again.
fn coin_prices(draft: RwSignal<FinancialPlan>) -> RwSignal<HashMap<&'static str, f64>> {
    let prices = RwSignal::new(HashMap::new());
    let asked = StoredValue::new(HashSet::new());
    let coins = Memo::new(move |_| {
        let mut coins: Vec<_> = draft.with(|p| p.assets.iter().filter_map(|a| coin_of(&a.name)).collect());
        coins.sort_unstable();
        coins.dedup();
        coins
    });
    Effect::new(move |_| {
        for coin in coins.get() {
            if asked.try_update_value(|asked| asked.insert(coin)) == Some(true) {
                spawn_local(async move {
                    if let Some(price) = fetch_coin_price(coin).await {
                        // The plan may be closed by now.
                        prices.try_update(|prices| prices.insert(coin, price));
                    }
                });
            }
        }
    });
    prices
}
