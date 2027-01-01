mod common;

use common::test_plan;
use finanzapp_core::storage::*;
use finanzapp_core::*;
use serde_json::{Value, json};

const T0: &str = "2026-11-28T10:00:00.000Z";
const T1: &str = "2026-11-28T11:00:00.000Z";
const T2: &str = "2026-11-28T12:00:00.000Z";

fn doc() -> PlanDocument {
    create_document("Anna", test_plan(), "Neu", T0)
}

#[test]
fn round_trips_through_the_file_format() {
    let original = append_revision(&doc(), &create_empty_plan(2026), "Zweite", T1).unwrap();
    assert_eq!(parse_document(&serialize_document(&original), "egal.json", T2), Ok(original));
}

#[test]
fn the_json_of_stored_files_stays_the_same() {
    let text = serialize_document(&doc());
    assert!(text.ends_with("}\n"));
    assert!(text.starts_with("{\n  \"format\": \"finanzapp-plan\",\n  \"formatVersion\": 3,\n  \"name\": \"Anna\","));
    assert!(text.contains("\"currentYear\": 2026,"), "whole numbers have no .0");
    assert!(text.contains("\"expectedReturn\": 0.05"));
    assert!(text.contains("\"unitPrice\": 80000"));
    assert_eq!(text.matches("unitPrice").count(), 1, "missing unit prices are left out");
}

#[test]
fn imports_a_plain_plan_export_of_earlier_versions_as_version_1() {
    let imported = parse_document(&serde_json::to_string(&test_plan()).unwrap(), "Anna Muster (1).json", T0).unwrap();
    assert_eq!(imported.name, "Anna Muster");
    assert_eq!(
        imported.revisions,
        vec![Revision {
            version: 1,
            saved_at: T0.into(),
            note: "Importiert aus älterem Export".into(),
            plan: test_plan()
        }]
    );
}

fn parse_value(value: Value) -> Result<PlanDocument, InvalidDocument> {
    parse_document(&value.to_string(), "x.json", T0)
}

#[test]
fn rejects_files_that_are_not_json_invalid_plans_and_broken_histories() {
    assert!(parse_document("{nope", "x.json", T0).is_err());
    assert!(parse_value(json!({ "assets": "x" })).is_err());

    let mut gap = serde_json::to_value(doc()).unwrap();
    gap["revisions"][0]["version"] = json!(2);
    let error = parse_value(gap).unwrap_err();
    assert!(error.to_string().contains("Version 1 erwartet"), "{error}");

    let mut unknown_format = serde_json::to_value(doc()).unwrap();
    unknown_format["formatVersion"] = json!(99);
    assert!(parse_value(unknown_format).is_err());

    let mut bad_plan = serde_json::to_value(doc()).unwrap();
    bad_plan["revisions"][0]["plan"]["assets"] = json!([{ "id": "a" }]);
    assert!(parse_value(bad_plan).is_err());
}

#[test]
fn appends_validated_revisions_only() {
    let next = append_revision(&doc(), &create_empty_plan(2026), " Update ", T1).unwrap();
    let latest = latest_revision(&next);
    assert_eq!((latest.version, latest.note.as_str(), latest.saved_at.as_str()), (2, "Update", T1));

    let mut invalid = test_plan();
    invalid.assumptions.retirement_year = 2000.0;
    assert!(append_revision(&doc(), &invalid, "", T1).is_err());
}

#[test]
fn restores_an_old_version_as_a_new_one_without_losing_history() {
    let changed = append_revision(&doc(), &create_empty_plan(2026), "", T1).unwrap();
    let restored = restore_revision(&changed, 1, T2).unwrap();
    let versions: Vec<_> = restored.revisions.iter().map(|r| r.version).collect();
    assert_eq!(versions, vec![1, 2, 3]);
    assert_eq!(latest_revision(&restored).plan, test_plan());
    assert!(restore_revision(&changed, 9, T2).is_err());
}

#[test]
fn detects_a_file_that_was_changed_elsewhere() {
    let known = doc();
    assert!(!is_changed_elsewhere(&known, &known));
    assert!(is_changed_elsewhere(&known, &append_revision(&known, &test_plan(), "", T1).unwrap()));
    assert!(is_changed_elsewhere(&known, &create_document("Anna", test_plan(), "Neu", T1)));
}

#[test]
fn derives_safe_file_names() {
    assert_eq!(file_name_for(&create_document("A/B: C", test_plan(), "", T0)), "A-B- C.json");
    assert_eq!(name_from_file_name("Plan (3).JSON"), "Plan");
    assert_eq!(name_from_file_name(".json"), "Unbenannt");
}

/// A plan as written by app versions with a fixed emergency fund.
fn plan_v1() -> Value {
    json!({
        "assumptions": {
            "currentYear": 2026, "retirementYear": 2036, "emergencyFund": 10_000, "monthlyNetSalary": 6000,
            "salaryPaymentsPerYear": 13, "withdrawalRate": 0.04, "inflation": 0.02,
            "statePensionReplacementRate": 0.6, "targetReplacementRate": 0.8
        },
        "assets": [{ "id": "etf", "name": "ETF", "category": "free", "balance": 20_000, "monthlyContribution": 500, "expectedReturn": 0.06 }],
        "history": [{ "year": 2025, "balances": { "etf": 15_000 } }]
    })
}

fn migrated() -> FinancialPlan {
    validate_plan_value(migrate_plan(plan_v1())).unwrap()
}

#[test]
fn migration_turns_the_emergency_fund_into_a_cash_asset_also_in_past_years() {
    let plan = migrated();
    assert_eq!(plan.assets[1], common::asset("notgroschen", "Notgroschen", AssetCategory::Cash, 10_000.0, 0.0, 0.0));
    assert_eq!(
        plan.history[0],
        common::snapshot(2025, &[("etf", 15_000.0), ("notgroschen", 10_000.0)], &[("notgroschen", 0.0)])
    );
}

#[test]
fn migration_keeps_all_totals_unchanged() {
    let evaluation = evaluate_plan(&migrated(), CalendarDate::new(2026, 11, 1));
    assert_eq!(evaluation.summary.wealth.current, 30_000.0);
    assert_eq!(evaluation.summary.wealth.current_invested, 20_000.0);
    assert_eq!(evaluation.projection.rows[0].total, 25_000.0); // 2025: 15'000 + 10'000 as before
    assert!(evaluation.projection.rows.iter().all(|row| row.cash == 10_000.0));
    assert!(evaluation.checks.iter().all(|c| c.kind != CheckKind::Integrity || c.passed));
}

#[test]
fn migration_drops_a_zero_emergency_fund_without_adding_an_asset() {
    let mut raw = plan_v1();
    raw["assumptions"]["emergencyFund"] = json!(0);
    let plan = migrate_plan(raw);
    assert_eq!(plan["assets"].as_array().unwrap().len(), 1);
    assert!(plan["assumptions"].get("emergencyFund").is_none());
}

#[test]
fn migration_avoids_id_collisions_and_leaves_current_plans_untouched() {
    let mut taken = plan_v1();
    let mut duplicate = taken["assets"][0].clone();
    duplicate["id"] = json!("notgroschen");
    taken["assets"].as_array_mut().unwrap().push(duplicate);
    assert_eq!(migrate_plan(taken)["assets"][2]["id"], json!("notgroschen-2"));

    let current = serde_json::to_value(migrated()).unwrap();
    assert_eq!(migrate_plan(current.clone()), current);
}

fn doc_v1() -> Value {
    json!({
        "format": "finanzapp-plan",
        "formatVersion": 1,
        "name": "Anna",
        "revisions": [{ "version": 1, "savedAt": T0, "note": "", "plan": plan_v1() }]
    })
}

#[test]
fn documents_of_format_1_are_upgraded_when_opened() {
    let document = parse_document(&doc_v1().to_string(), "Anna.json", T1).unwrap();
    assert_eq!(document.format_version, 3);
    let ids: Vec<_> = document.revisions[0].plan.assets.iter().map(|a| a.id.as_str()).collect();
    assert_eq!(ids, vec!["etf", "notgroschen"]);
}

#[test]
fn documents_of_format_2_are_upgraded_and_format_3_is_left_alone() {
    let mut v2 = doc_v1();
    v2["formatVersion"] = json!(2);
    let v3 = migrate_document(v2);
    assert_eq!(v3["formatVersion"], json!(3));
    assert!(v3["revisions"][0]["plan"]["assumptions"].get("statePensionReplacementRate").is_none());
    assert_eq!(migrate_document(v3.clone()), v3);
}

#[test]
fn migration_splits_ahv_and_pk_and_keeps_their_sum() {
    let plan = migrated();
    // 60 % of 6'000; AHV from 6'000 × 13 net ≈ 89'655 gross: 1'310.40 + 8/600 × 89'655 ≈ 2'506.
    assert_eq!(plan.assumptions.ahv_monthly, Some(2506.0));
    assert_eq!(plan.assumptions.pension_fund_monthly, Some(3600.0 - 2506.0));
}

#[test]
fn migration_gives_everything_to_the_ahv_when_the_amount_is_small() {
    let mut raw = plan_v1();
    raw["assumptions"]["statePensionReplacementRate"] = json!(0.1);
    let plan = validate_plan_value(migrate_plan(raw)).unwrap();
    assert_eq!(plan.assumptions.ahv_monthly, Some(600.0));
    assert_eq!(plan.assumptions.pension_fund_monthly, Some(0.0));
}

#[test]
fn plain_exports_with_an_emergency_fund_are_migrated_too() {
    let document = parse_document(&plan_v1().to_string(), "Alt.json", T1).unwrap();
    let ids: Vec<_> = document.revisions[0].plan.assets.iter().map(|a| a.id.as_str()).collect();
    assert_eq!(ids, vec!["etf", "notgroschen"]);
}

/// A stored file of format 2 opens, is upgraded to format 3,
/// and from then on is written back identically.
#[test]
fn files_of_format_2_open_and_round_trip_after_the_upgrade() {
    let original = include_str!("fixtures/anna.json");
    let document = parse_document(original, "Anna.json", T2).unwrap();
    assert_eq!(document.format_version, 3);
    let written = serialize_document(&document);
    assert!(written.contains("\"ahvMonthly\": 2506,\n"));
    assert!(written.contains("\"pensionFundMonthly\": 1094,\n          \"targetReplacementRate\": 0.8"));
    assert!(written.contains("\"contributionsGrowWithInflation\": false\n"));
    // Per revision two lines more: two amounts instead of one rate, and one setting.
    assert_eq!(written.lines().count(), original.lines().count() + 2 * document.revisions.len());
    let reopened = parse_document(&written, "Anna.json", T2).unwrap();
    assert_eq!(serialize_document(&reopened), written);
}

/// Files with the former setting still open; it no longer has any effect.
#[test]
fn the_former_setting_for_cash_is_ignored() {
    let mut raw = serde_json::to_value(common::test_plan()).unwrap();
    raw["assumptions"]["cashCountsForRetirement"] = json!(true);
    assert_eq!(validate_plan_value(raw).unwrap(), common::test_plan());
}

#[test]
fn the_contribution_day_is_only_written_if_there_is_one() {
    let mut plan = common::test_plan();
    let write =
        |plan: &FinancialPlan| serialize_document(&create_document("Anna", plan.clone(), "", "2026-12-25T10:00:00Z"));
    assert!(!write(&plan).contains("contributionDay"));
    plan.assets[1].contribution_day = Some(25.0);
    let text = write(&plan);
    assert!(text.contains("\"contributionDay\": 25\n") || text.contains("\"contributionDay\": 25,"));
    assert_eq!(parse_document(&text, "Anna.json", "2026-12-25T10:00:00Z").unwrap().revisions[0].plan, plan);
}

#[test]
fn the_costs_are_only_written_if_there_are_some() {
    let mut plan = common::test_plan();
    let write =
        |plan: &FinancialPlan| serialize_document(&create_document("Anna", plan.clone(), "", "2026-12-25T10:00:00Z"));
    assert!(!write(&plan).contains("costs"));
    plan.assets[1].costs = Some(0.0022);
    assert_eq!(parse_document(&write(&plan), "Anna.json", "2026-12-25T10:00:00Z").unwrap().revisions[0].plan, plan);
}
