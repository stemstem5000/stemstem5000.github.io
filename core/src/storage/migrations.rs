//! Upgrades content written by earlier app versions to the current format.
//! Works on raw JSON before validation, so nothing is silently dropped.

use serde_json::{Map, Value, json};

pub const CASH_ASSET_NAME: &str = "Notgroschen";
const CASH_ASSET_ID: &str = "notgroschen";

fn unique_id(base: &str, assets: &[Value]) -> String {
    let taken = |id: &str| assets.iter().any(|a| a.get("id").and_then(Value::as_str) == Some(id));
    let mut id = base.to_owned();
    let mut n = 2;
    while taken(&id) {
        id = format!("{base}-{n}");
        n += 1;
    }
    id
}

/// Adds `key: value` to an object field of `object`, creating the object if it is missing or not an object.
fn insert_into(object: &mut Map<String, Value>, field: &str, key: &str, value: Value) {
    let target = object.entry(field).or_insert_with(|| Value::Object(Map::new()));
    if !target.is_object() {
        *target = Value::Object(Map::new());
    }
    target.as_object_mut().expect("object").insert(key.to_owned(), value);
}

/// Plan v1 → v2: the fixed emergency fund (`assumptions.emergencyFund`) becomes
/// a cash asset. Past years get the same amount, so all totals stay unchanged.
/// Plans without the field are returned as they are.
pub fn migrate_plan(mut raw: Value) -> Value {
    let Some(plan) = raw.as_object_mut() else { return raw };
    let Some(assumptions) = plan.get_mut("assumptions").and_then(Value::as_object_mut) else { return raw };
    let Some(emergency_fund) = assumptions.shift_remove("emergencyFund") else { return raw };

    let amount = match emergency_fund.as_f64() {
        Some(amount) if amount > 0.0 => amount,
        _ => return raw,
    };

    let mut assets = match plan.get("assets") {
        Some(Value::Array(assets)) => assets.clone(),
        _ => Vec::new(),
    };
    let id = unique_id(CASH_ASSET_ID, &assets);
    assets.push(json!({
        "id": id, "name": CASH_ASSET_NAME, "category": "cash",
        "balance": emergency_fund, "monthlyContribution": 0, "expectedReturn": 0,
    }));
    plan.insert("assets".to_owned(), Value::Array(assets));

    let mut history = match plan.get("history") {
        Some(Value::Array(history)) => history.clone(),
        _ => Vec::new(),
    };
    for snapshot in history.iter_mut().filter_map(Value::as_object_mut) {
        insert_into(snapshot, "balances", &id, json!(amount));
        insert_into(snapshot, "contributions", &id, json!(0));
    }
    plan.insert("history".to_owned(), Value::Array(history));
    raw
}

/// Document format 1 → 2: every revision's plan is migrated.
pub fn migrate_document(mut raw: Value) -> Value {
    let Some(document) = raw.as_object_mut() else { return raw };
    let is_v1 = document.get("formatVersion").and_then(Value::as_f64) == Some(1.0);
    if !is_v1 || !document.get("revisions").is_some_and(Value::is_array) {
        return raw;
    }
    document.insert("formatVersion".to_owned(), json!(2));
    let revisions = document.get_mut("revisions").and_then(Value::as_array_mut).expect("array");
    for revision in revisions.iter_mut().filter_map(Value::as_object_mut) {
        if let Some(plan) = revision.get_mut("plan") {
            *plan = migrate_plan(plan.take());
        }
    }
    raw
}
