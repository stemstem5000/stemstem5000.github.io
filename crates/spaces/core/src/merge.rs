//! Building blocks for the three-way merge of the apps' documents
//! ([`SpaceDocument::merge`](crate::SpaceDocument::merge)). `base` is the state
//! both sides started from; what only one side changed is taken from that
//! side; if both changed the same thing, `mine` wins.

use std::collections::{HashMap, HashSet};
use std::hash::Hash;

use serde::Serialize;
use serde::de::DeserializeOwned;
use serde_json::{Map, Value};

/// Whoever changed it; `mine` if both did. None means absent or removed.
pub fn pick<T: PartialEq + Clone>(base: Option<&T>, mine: Option<&T>, theirs: Option<&T>) -> Option<T> {
    if mine == base { theirs.cloned() } else { mine.cloned() }
}

/// Merges lists of items with keys: their order first, then what only exists
/// on my side, in my order. If I moved items, my order counts instead, with
/// what only exists on their side behind the item it follows there. `combine` decides per key (see [`pick`],
/// [`pick_fields`]); None drops the item.
pub fn merge_keyed<T: Clone, K: Clone + Eq + Hash>(
    base: &[T],
    mine: &[T],
    theirs: &[T],
    key: impl Fn(&T) -> K,
    combine: impl Fn(Option<&T>, Option<&T>, Option<&T>) -> Option<T>,
) -> Vec<T> {
    let by_key = |list: &[T]| list.iter().map(|item| (key(item), item.clone())).collect::<HashMap<_, _>>();
    let (b, m, t) = (by_key(base), by_key(mine), by_key(theirs));
    let mut seen = HashSet::new();
    let order: Vec<K> = if order_of(base, &key, &m, &t) == order_of(mine, &key, &b, &t) {
        theirs.iter().chain(mine).map(&key).filter(|k| seen.insert(k.clone())).collect()
    } else {
        let mut order: Vec<K> = mine.iter().map(&key).filter(|k| seen.insert(k.clone())).collect();
        let mut before = None;
        for k in theirs.iter().map(&key) {
            if seen.insert(k.clone()) {
                let at = before.and_then(|b| order.iter().position(|o| *o == b)).map_or(0, |i| i + 1);
                order.insert(at, k.clone());
            }
            before = Some(k);
        }
        order
    };
    order
        .into_iter()
        .filter_map(|k| combine(b.get(&k), m.get(&k), t.get(&k)))
        .collect()
}

/// The keys of a list that both other sides have, too.
fn order_of<T, K: Eq + Hash>(
    list: &[T],
    key: impl Fn(&T) -> K,
    one: &HashMap<K, T>,
    other: &HashMap<K, T>,
) -> Vec<K> {
    list.iter().map(key).filter(|k| one.contains_key(k) && other.contains_key(k)).collect()
}

fn as_map<T: Serialize>(value: &T) -> Map<String, Value> {
    match serde_json::to_value(value) {
        Ok(Value::Object(map)) => map,
        _ => Map::new(),
    }
}

/// Field by field, for a struct that serializes to a JSON object: each field
/// as [`pick`] would choose it. Lists and nested objects count as one value.
/// A field of mine that does not read back, like a number still being typed, is
/// taken from `theirs`; should that not help, falls back to `mine`.
pub fn merge_fields<T: Serialize + DeserializeOwned + Clone>(base: &T, mine: &T, theirs: &T) -> T {
    let (b, m, t) = (as_map(base), as_map(mine), as_map(theirs));
    let mut merged = m.clone();
    for (field, value) in &t {
        if m.get(field) == b.get(field) {
            merged.insert(field.clone(), value.clone());
        }
    }
    // A field only I removed stays removed; one only they removed goes.
    merged.retain(|field, value| t.contains_key(field) || b.get(field) != Some(value));
    serde_json::from_value(Value::Object(merged.clone())).unwrap_or_else(|_| {
        for (field, value) in &mut merged {
            // JSON has no NaN: it became null.
            if value.is_null()
                && let Some(theirs) = t.get(field)
            {
                value.clone_from(theirs);
            }
        }
        serde_json::from_value(Value::Object(merged)).unwrap_or_else(|_| mine.clone())
    })
}

/// For [`merge_keyed`]: an item kept on all three sides is merged field by
/// field; added or removed on one side, that side counts.
pub fn pick_fields<T: Serialize + DeserializeOwned + Clone + PartialEq>(
    base: Option<&T>,
    mine: Option<&T>,
    theirs: Option<&T>,
) -> Option<T> {
    match (base, mine, theirs) {
        (Some(b), Some(m), Some(t)) => Some(merge_fields(b, m, t)),
        _ => pick(base, mine, theirs),
    }
}
