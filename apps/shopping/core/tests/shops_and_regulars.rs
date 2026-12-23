//! An order per shop, and what is bought regularly.

use einkaufen_core::*;
use serde_json::json;

fn add(list: &mut ShoppingList, text: &str) {
    let mut n = list.items.len();
    add_entries(list, text, || {
        n += 1;
        format!("{text}{n}")
    });
}

fn order(list: &ShoppingList, shop: Option<&str>) -> Vec<String> {
    departments_in(list, shop).into_iter().map(|d| d.id).collect()
}

/// Buys it on each of these days.
fn buy(list: &mut ShoppingList, name: &str, days: &[&str]) {
    for day in days {
        add(list, name);
        for item in &mut list.items {
            item.done = item.name == name;
        }
        finish_shopping(list, day);
    }
}

#[test]
fn each_shop_has_its_own_order() {
    let mut list = create_empty_list();
    add_shop(&mut list, " Coop ", "c".into());
    add_shop(&mut list, "  ", "x".into());
    assert_eq!(list.shops.len(), 1);
    assert_eq!(list.shops[0].name, "Coop");
    assert_eq!(order(&list, Some("c")), order(&list, None));

    move_department(&mut list, Some("c"), "bread", -1);
    assert_eq!(order(&list, Some("c"))[..2], ["bread", "produce"]);
    assert_eq!(order(&list, None)[..2], ["produce", "bread"]);
    add(&mut list, "Brot, Äpfel");
    let shown = |shop| open_by_department(&list, shop).into_iter().map(|(d, _)| d.id).collect::<Vec<_>>();
    assert_eq!(shown(Some("c")), ["bread", "produce"]);
    assert_eq!(shown(None), ["produce", "bread"]);
    // Gone, e.g. removed on another device: the usual order.
    assert_eq!(shown(Some("gone")), ["produce", "bread"]);
    assert_eq!(validate_list(&list).unwrap(), list);
}

#[test]
fn a_shop_follows_added_and_removed_departments() {
    let mut list = create_empty_list();
    add_shop(&mut list, "Coop", "c".into());
    move_department(&mut list, Some("c"), OTHER, -1);
    add_department(&mut list, "Metzger", "butcher".into());
    // After «Haushalt», which it follows usually.
    assert_eq!(order(&list, Some("c")).iter().rev().take(3).collect::<Vec<_>>(), ["butcher", "household", OTHER]);
    move_department(&mut list, Some("c"), "butcher", -1);
    assert_eq!(order(&list, Some("c")).last().unwrap(), "household");
    remove_department(&mut list, "butcher");
    assert_eq!(order(&list, Some("c")).len(), 9);
    assert!(!list.shops[0].order.contains(&"butcher".to_owned()));
}

#[test]
fn two_people_change_different_shops() {
    let mut base = create_empty_list();
    add_shop(&mut base, "Coop", "c".into());
    let (mut mine, mut theirs) = (base.clone(), base.clone());
    move_department(&mut mine, Some("c"), "bread", -1);
    rename_shop(&mut theirs, "c", "Coop Bahnhof");
    add_shop(&mut theirs, "Migros", "m".into());
    remove_department(&mut theirs, "frozen");
    for merged in [merge_lists(&base, &mine, &theirs), merge_lists(&base, &theirs, &mine)] {
        let merged = validate_list(&merged).unwrap();
        assert_eq!(merged.shops.len(), 2);
        assert_eq!(merged.shops[0].name, "Coop Bahnhof");
        assert_eq!(order(&merged, Some("m")).len(), 8);
        assert!(!order(&merged, Some("c")).contains(&"frozen".to_owned()));
    }
}

#[test]
fn lists_from_before_stay_readable() {
    let old = json!({
        "items": [], "articles": [{ "name": "Kaffee", "bought": 4 }],
        "departments": [{ "id": "other", "name": "Sonstiges" }],
    });
    let list = validate_list_value(old).unwrap();
    assert!(list.shops.is_empty() && list.articles[0].dates.is_empty());
    assert!(running_out(&list, "2026-12-23", 5).is_empty());
}

#[test]
fn a_rhythm_is_found_after_three_times() {
    let mut list = create_empty_list();
    buy(&mut list, "Kaffee", &["2026-11-01", "2026-11-22"]);
    assert!(regulars(&list).is_empty());
    buy(&mut list, "Kaffee", &["2026-12-13", "2026-12-13"]);
    let coffee = Regular { name: "Kaffee".into(), days: 21, last: Some("2026-12-13".into()) };
    assert_eq!(regulars(&list), [coffee]);

    // Three weeks later, a little before it is empty.
    assert!(running_out(&list, "2026-12-30", 5).is_empty());
    assert_eq!(running_out(&list, "2026-12-31", 5), ["Kaffee"]);
    assert_eq!(running_out(&list, "2027-01-10", 5), ["Kaffee"]);
    // Nobody buys it any more.
    assert!(running_out(&list, "2027-03-01", 5).is_empty());
    // On the list already.
    add(&mut list, "Kaffee");
    assert!(running_out(&list, "2026-12-31", 5).is_empty());
}

#[test]
fn irregular_articles_are_no_reminder_but_one_holiday_does_not_matter() {
    let mut list = create_empty_list();
    buy(&mut list, "Kerzen", &["2026-01-01", "2026-01-03", "2026-06-01", "2026-06-04", "2026-12-01"]);
    assert!(regulars(&list).is_empty());
    buy(&mut list, "Milch", &["2026-11-01", "2026-11-08", "2026-11-15", "2026-12-06", "2026-12-13"]);
    assert_eq!(regulars(&list)[0].days, 7);
}

#[test]
fn still_enough_asks_again_later() {
    let mut list = create_empty_list();
    buy(&mut list, "Kaffee", &["2026-11-01", "2026-11-22", "2026-12-13"]);
    still_enough(&mut list, "Kaffee", "2027-01-02");
    assert!(running_out(&list, "2027-01-08", 5).is_empty());
    assert_eq!(running_out(&list, "2027-01-09", 5), ["Kaffee"]);
    assert_eq!(validate_list(&list).unwrap(), list);
    // Bought: starts from the beginning.
    buy(&mut list, "Kaffee", &["2027-01-03"]);
    assert_eq!(list.article("Kaffee").unwrap().later, None);
}

#[test]
fn a_rhythm_set_by_hand_counts() {
    let mut list = create_empty_list();
    set_rhythm(&mut list, "Putzmittel", Some(60));
    assert_eq!(regulars(&list)[0].last, None);
    assert!(running_out(&list, "2026-12-23", 5).is_empty());
    buy(&mut list, "Putzmittel", &["2026-06-01"]);
    assert_eq!(running_out(&list, "2026-12-23", 5), ["Putzmittel"]);
    set_rhythm(&mut list, "Putzmittel", Some(NEVER));
    assert!(regulars(&list).is_empty() && running_out(&list, "2026-12-23", 5).is_empty());
    set_rhythm(&mut list, "Putzmittel", None);
    assert_eq!(list.article("Putzmittel").unwrap().every, None);
}

#[test]
fn only_the_last_days_are_kept() {
    let mut list = create_empty_list();
    let days: Vec<String> = (1..=20).map(|d| format!("2026-12-{d:02}")).collect();
    buy(&mut list, "Brot", &days.iter().map(String::as_str).collect::<Vec<_>>());
    let bread = list.article("Brot").unwrap();
    assert_eq!((bread.bought, bread.dates.len(), bread.dates[0].as_str()), (20, MAX_DATES, "2026-12-13"));
    // A broken day is left out, not an error.
    list.articles[0].dates.push("gestern".into());
    assert_eq!(validate_list(&list).unwrap().articles[0].dates.len(), MAX_DATES);
}

#[test]
fn rhythms_in_words() {
    let words: Vec<String> = [1, 3, 7, 14, 21, 30, 60, 90].into_iter().map(rhythm_text).collect();
    assert_eq!(
        words,
        [
            "jeden Tag",
            "alle 3 Tage",
            "jede Woche",
            "alle 2 Wochen",
            "alle 3 Wochen",
            "jeden Monat",
            "alle 2 Monate",
            "alle 3 Monate"
        ]
    );
}
