mod common;

use budget_core::income_mut;
use budget_core::storage::*;
use common::test_budget;

const T0: &str = "2026-11-28T10:00:00.000Z";
const T1: &str = "2026-11-28T11:00:00.000Z";

/// A file as written by the TypeScript app (`JSON.stringify(doc, null, 2)` plus newline).
const TYPESCRIPT_FILE: &str = r#"{
  "format": "budget-app",
  "formatVersion": 1,
  "name": "Mein Budget",
  "revisions": [
    {
      "version": 1,
      "savedAt": "2026-11-28T10:00:00.000Z",
      "note": "Neues Budget",
      "budget": {
        "incomes": [
          {
            "id": "income-1",
            "name": "Lohn",
            "amount": 5000
          }
        ],
        "categories": [
          {
            "id": "category-1",
            "name": "Wohnen",
            "amount": 1800,
            "items": []
          },
          {
            "id": "category-2",
            "name": "Abos",
            "amount": 0,
            "items": [
              {
                "id": "item-1",
                "name": "Handy",
                "amount": 30
              },
              {
                "id": "item-2",
                "name": "Streaming",
                "amount": 20.5
              }
            ]
          }
        ]
      }
    }
  ]
}
"#;

#[test]
fn round_trips_through_json() {
    let doc = create_document("Test", test_budget(), "Neu", T0);
    assert_eq!(parse_document(&serialize_document(&doc)).unwrap(), doc);
}

#[test]
fn writes_files_of_the_typescript_app_back_byte_for_byte() {
    let doc = parse_document(TYPESCRIPT_FILE).unwrap();
    assert_eq!(doc.name, "Mein Budget");
    assert_eq!(serialize_document(&doc), TYPESCRIPT_FILE);
}

#[test]
fn appends_and_restores_versions_without_losing_history() {
    let doc = create_document("Test", test_budget(), "Neu", T0);
    let mut raised = test_budget();
    income_mut(&mut raised, "income-1").unwrap().amount = 6000.0;
    let changed = append_revision(&doc, &raised, " Lohnerhöhung ", T1).unwrap();
    assert_eq!(latest_revision(&changed).note, "Lohnerhöhung");
    let restored = restore_revision(&changed, 1, T1).unwrap();
    let versions: Vec<u32> = restored.revisions.iter().map(|r| r.version).collect();
    assert_eq!(versions, [1, 2, 3]);
    assert_eq!(latest_revision(&restored).budget, test_budget());
    assert_eq!(latest_revision(&restored).note, "Wiederhergestellt aus Version 1");
    assert!(restore_revision(&changed, 9, T1).is_err());
}

#[test]
fn refuses_to_append_an_invalid_budget() {
    let doc = create_document("Test", test_budget(), "Neu", T0);
    let mut bad = test_budget();
    bad.incomes[0].amount = -1.0;
    let error = append_revision(&doc, &bad, "", T1).unwrap_err();
    assert_eq!(error.issues[0].path, "incomes.0.amount");
}

#[test]
fn rejects_broken_files() {
    assert!(parse_document("{").is_err());
    assert!(parse_document(r#"{"format":"finanzapp-plan","formatVersion":1}"#).is_err());

    let doc = create_document("Test", test_budget(), "Neu", T0);
    let mut broken = doc.clone();
    broken.revisions[0].version = 2;
    let error = parse_document(&serialize_document(&broken)).unwrap_err();
    assert_eq!(error.issues[0].path, "revisions.0.version");

    let mut bad_amount = doc;
    bad_amount.revisions[0].budget.categories[0].amount = -5.0;
    let error = parse_document(&serialize_document(&bad_amount)).unwrap_err();
    assert_eq!(error.issues[0].path, "revisions.0.budget.categories.0.amount");
}

#[test]
fn detects_changes_made_elsewhere() {
    let doc = create_document("Test", test_budget(), "Neu", T0);
    let elsewhere = append_revision(&doc, &test_budget(), "", T1).unwrap();
    assert!(!is_changed_elsewhere(&doc, &doc));
    assert!(is_changed_elsewhere(&doc, &elsewhere));
}

#[test]
fn names_files_safely() {
    let doc = create_document(" Budget 2027/Q1 ", test_budget(), "", T0);
    assert_eq!(file_name_for(&doc), "Budget 2027-Q1.json");
}
