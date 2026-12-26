//! Combines two people's changes to the same plan (three-way merge), for plans
//! kept online and edited on several devices. `base` is the state both started
//! from. What only one side changed is taken from that side; if both changed
//! the same value, `mine` wins. Assumptions merge field by field, assets one by
//! one, past years per asset.
//!
//! New assets have random ids. Until December 2026 they were counted
//! (`asset-3`), so two devices adding one at the same time picked the same id.
//! For those my new ones whose id the other side used for something else get
//! the next free number before merging: both are kept.

use std::collections::HashSet;

use spaces_core::merge::{merge_fields, merge_keyed, pick, pick_fields};

use crate::plan::{Amounts, Assumptions, FinancialPlan, YearEndSnapshot};

fn merge_amounts(base: &Amounts, mine: &Amounts, theirs: &Amounts) -> Amounts {
    let mut keys: Vec<&String> = theirs.keys().collect();
    keys.extend(mine.keys().filter(|k| !theirs.contains_key(*k)));
    keys.into_iter()
        .filter_map(|k| {
            let bits = |m: &Amounts| m.get(k).map(|v| v.to_bits());
            let value = if bits(mine) == bits(base) { theirs.get(k) } else { mine.get(k) };
            value.map(|v| (k.clone(), *v))
        })
        .collect()
}

fn merge_year(
    base: Option<&YearEndSnapshot>,
    mine: Option<&YearEndSnapshot>,
    theirs: Option<&YearEndSnapshot>,
) -> Option<YearEndSnapshot> {
    let (Some(b), Some(m), Some(t)) = (base, mine, theirs) else { return pick(base, mine, theirs) };
    Some(YearEndSnapshot {
        year: m.year,
        balances: merge_amounts(&b.balances, &m.balances, &t.balances),
        contributions: merge_amounts(&b.contributions, &m.contributions, &t.contributions),
    })
}

/// `mine` with fresh ids for its new assets whose id `theirs` uses for another new asset.
pub(crate) fn separate_new_ids(base: &FinancialPlan, mine: &FinancialPlan, theirs: &FinancialPlan) -> FinancialPlan {
    let mut used: HashSet<String> =
        base.assets.iter().chain(&mine.assets).chain(&theirs.assets).map(|a| a.id.clone()).collect();
    let mut result = mine.clone();
    for asset in &mut result.assets {
        let clash = theirs.assets.iter().find(|t| t.id == asset.id);
        if base.assets.iter().any(|b| b.id == asset.id) || !clash.is_some_and(|t| t != asset) {
            continue;
        }
        let mut n = 1;
        while used.contains(&format!("asset-{n}")) {
            n += 1;
        }
        let fresh = format!("asset-{n}");
        used.insert(fresh.clone());
        let old = std::mem::replace(&mut asset.id, fresh.clone());
        for snapshot in &mut result.history {
            for amounts in [&mut snapshot.balances, &mut snapshot.contributions] {
                if let Some(index) = amounts.get_index_of(&old) {
                    amounts.splice(index..=index, [(fresh.clone(), amounts[index])]);
                }
            }
        }
    }
    result
}

pub fn merge_plans(base: &FinancialPlan, mine: &FinancialPlan, theirs: &FinancialPlan) -> FinancialPlan {
    let mine = &separate_new_ids(base, mine, theirs);
    let mut merged = FinancialPlan {
        assumptions: merge_fields::<Assumptions>(&base.assumptions, &mine.assumptions, &theirs.assumptions),
        assets: merge_keyed(&base.assets, &mine.assets, &theirs.assets, |a| a.id.clone(), pick_fields),
        history: {
            let mut years = merge_keyed(&base.history, &mine.history, &theirs.history, |s| s.year, merge_year);
            years.sort_by_key(|s| s.year);
            years
        },
    };
    // One side removed an asset, the other added a year with it: such a plan would not open.
    let ids: HashSet<&str> = merged.assets.iter().map(|a| a.id.as_str()).collect();
    for snapshot in &mut merged.history {
        snapshot.balances.retain(|id, _| ids.contains(id.as_str()));
        snapshot.contributions.retain(|id, _| ids.contains(id.as_str()));
    }
    merged
}
