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
/// on my side, in my order. `combine` decides per key (see [`pick`],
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
    theirs
        .iter()
        .chain(mine)
        .map(&key)
        .filter(|k| seen.insert(k.clone()))
        .filter_map(|k| combine(b.get(&k), m.get(&k), t.get(&k)))
        .collect()
}

fn as_map<T: Serialize>(value: &T) -> Map<String, Value> {
    match serde_json::to_value(value) {
        Ok(Value::Object(map)) => map,
        _ => Map::new(),
    }
}

/// Field by field, for a struct that serializes to a JSON object: each field
/// as [`pick`] would choose it. Lists and nested objects count as one value.
/// Falls back to `mine` should the result not read back.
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
    serde_json::from_value(Value::Object(merged)).unwrap_or_else(|_| mine.clone())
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
