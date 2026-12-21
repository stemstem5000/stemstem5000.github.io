//! Upgrades content written by earlier app versions to the current format.
//! Works on raw JSON before validation, so nothing is silently dropped.

use serde_json::{Map, Value, json};

use crate::pensions::ahv_pension_for_net_salary;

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

/// Upgrades a plan of any earlier version; current plans are returned as they are.
pub fn migrate_plan(raw: Value) -> Value {
    split_state_pension(move_emergency_fund_to_assets(raw))
}

/// Plan v2 → v3: AHV and PK together as share of the salary
/// (`assumptions.statePensionReplacementRate`) become two amounts per month,
/// `ahvMonthly` and `pensionFundMonthly`. Their sum is the former amount; the
/// AHV part is the estimate from the salary, at most the whole amount.
fn split_state_pension(mut raw: Value) -> Value {
    let Some(assumptions) = raw.get_mut("assumptions").and_then(Value::as_object_mut) else { return raw };
    let Some(rate) = assumptions.shift_remove("statePensionReplacementRate") else { return raw };
    let number = |key: &str| assumptions.get(key).and_then(Value::as_f64);
    let (Some(rate), Some(salary)) = (rate.as_f64(), number("monthlyNetSalary")) else { return raw };
    let payments = number("salaryPaymentsPerYear").unwrap_or(12.0);
    let year = number("currentYear").unwrap_or(0.0) as i32;
    let total = rate * salary;
    if !total.is_finite() || total < 0.0 {
        return raw;
    }
    let ahv = ahv_pension_for_net_salary(salary, payments, year).min(total).round();
    let pension_fund = (total - ahv).max(0.0).round();
    // In the order of the fields, before targetReplacementRate.
    let target = assumptions.shift_remove("targetReplacementRate");
    assumptions.insert("ahvMonthly".to_owned(), json!(ahv));
    assumptions.insert("pensionFundMonthly".to_owned(), json!(pension_fund));
    if let Some(target) = target {
        assumptions.insert("targetReplacementRate".to_owned(), target);
    }
    raw
}

/// Plan v1 → v2: the fixed emergency fund (`assumptions.emergencyFund`) becomes
/// a cash asset. Past years get the same amount, so all totals stay unchanged.
/// Plans without the field are returned as they are.
fn move_emergency_fund_to_assets(mut raw: Value) -> Value {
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

/// Document formats 1 and 2 → 3: every revision's plan is migrated.
pub fn migrate_document(mut raw: Value) -> Value {
    let Some(document) = raw.as_object_mut() else { return raw };
    let version = document.get("formatVersion").and_then(Value::as_f64);
    if !matches!(version, Some(1.0 | 2.0)) || !document.get("revisions").is_some_and(Value::is_array) {
        return raw;
    }
    document.insert("formatVersion".to_owned(), json!(3));
    let revisions = document.get_mut("revisions").and_then(Value::as_array_mut).expect("array");
    for revision in revisions.iter_mut().filter_map(Value::as_object_mut) {
        if let Some(plan) = revision.get_mut("plan") {
            *plan = migrate_plan(plan.take());
        }
    }
    raw
}
