//! Combines two people's changes to the same plan (three-way merge), for plans
//! kept online and edited on several devices. `base` is the state both started
//! from. What only one side changed is taken from that side; if both changed
//! the same value, `mine` wins. Assumptions merge field by field, assets one by
//! one, past years per asset.
//!
//! New assets get the next free id (`asset-3`), so two devices adding one at the
//! same time pick the same id. Before merging, my new assets whose id the other
//! side used for something else get a fresh id: both are kept.

use std::collections::{HashMap, HashSet};

use serde_json::{Map, Value};

use crate::plan::{Amounts, Asset, Assumptions, FinancialPlan, YearEndSnapshot};

/// Whoever changed it; `mine` if both did. None means removed.
fn pick<T: PartialEq + Clone>(base: Option<&T>, mine: Option<&T>, theirs: Option<&T>) -> Option<T> {
    if mine == base { theirs.cloned() } else { mine.cloned() }
}

/// Merges lists of items with keys: their order first, then what only exists on my side, in my order.
fn merge_keyed<T: Clone, K: Clone + Eq + std::hash::Hash>(
    base: &[T],
    mine: &[T],
    theirs: &[T],
    key: impl Fn(&T) -> K,
    combine: impl Fn(Option<&T>, Option<&T>, Option<&T>) -> Option<T>,
) -> Vec<T> {
    let by_key = |list: &[T]| list.iter().map(|item| (key(item), item.clone())).collect::<HashMap<_, _>>();
    let (b, m, t) = (by_key(base), by_key(mine), by_key(theirs));
    let mut seen = HashSet::new();
    theirs
        .iter()
        .chain(mine)
        .map(&key)
        .filter(|k| seen.insert(k.clone()))
        .filter_map(|k| combine(b.get(&k), m.get(&k), t.get(&k)))
        .collect()
}

fn as_map<T: serde::Serialize>(value: &T) -> Map<String, Value> {
    match serde_json::to_value(value) {
        Ok(Value::Object(map)) => map,
        _ => Map::new(),
    }
}

/// Field by field; falls back to `mine` should the result not read back.
fn merge_fields<T: serde::Serialize + serde::de::DeserializeOwned + Clone>(base: &T, mine: &T, theirs: &T) -> T {
    let (b, m, t) = (as_map(base), as_map(mine), as_map(theirs));
    let mut merged = m.clone();
    for (field, value) in &t {
        if m.get(field) == b.get(field) {
            merged.insert(field.clone(), value.clone());
        }
    }
    serde_json::from_value(Value::Object(merged)).unwrap_or_else(|_| mine.clone())
}

fn merge_asset(base: Option<&Asset>, mine: Option<&Asset>, theirs: Option<&Asset>) -> Option<Asset> {
    let (Some(b), Some(m), Some(t)) = (base, mine, theirs) else { return pick(base, mine, theirs) };
    Some(merge_fields::<Asset>(b, m, t))
}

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
fn separate_new_ids(base: &FinancialPlan, mine: &FinancialPlan, theirs: &FinancialPlan) -> FinancialPlan {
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
    FinancialPlan {
        assumptions: merge_fields::<Assumptions>(&base.assumptions, &mine.assumptions, &theirs.assumptions),
        assets: merge_keyed(&base.assets, &mine.assets, &theirs.assets, |a| a.id.clone(), merge_asset),
        history: {
            let mut years = merge_keyed(&base.history, &mine.history, &theirs.history, |s| s.year, merge_year);
            years.sort_by_key(|s| s.year);
            years
        },
    }
}
