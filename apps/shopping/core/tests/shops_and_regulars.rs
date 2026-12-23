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

/// «Vorrat: Kaffee, Tee»
fn sections(list: &ShoppingList, shop: Option<&str>) -> Vec<String> {
    let names = |groups: Vec<Group>| groups.into_iter().map(|g| g.name).collect::<Vec<_>>().join(", ");
    open_by_department(list, shop).into_iter().map(|(d, groups)| format!("{}: {}", d.name, names(groups))).collect()
}

fn with_shops() -> ShoppingList {
    let mut list = create_empty_list();
    for (name, id) in [("Coop City", "c"), ("Migros", "m"), ("Apotheke", "a"), ("Bäckerei", "b")] {
        add_shop(&mut list, name, id.into());
    }
    list
}

#[test]
fn special_shops_have_only_their_own_articles() {
    let mut list = with_shops();
    assert_eq!(list.shops.iter().map(|s| s.special).collect::<Vec<_>>(), [false, false, true, true]);
    add(&mut list, "Milch, Pflaster, Gipfeli, Rahm");
    set_shop(&mut list, "Pflaster", Some("a"));
    set_shop(&mut list, "Gipfeli", Some("b"));
    set_shop(&mut list, "Rahm", Some("m"));
    let dairy = "Milch, Käse & Eier";
    assert_eq!(
        sections(&list, None),
        [format!("{dairy}: Milch, Rahm"), "Apotheke: Pflaster".into(), "Bäckerei: Gipfeli".into()]
    );
    assert_eq!(sections(&list, Some("a")), ["Apotheke: Pflaster"]);
    assert_eq!(sections(&list, Some("m")), [format!("{dairy}: Milch, Rahm")]);
    assert_eq!(sections(&list, Some("c")), [format!("{dairy}: Milch")]);
    assert_eq!([None, Some("a"), Some("m"), Some("c")].map(|shop| open_elsewhere(&list, shop)), [0, 3, 2, 3]);
    // Where the section does not say it, the line does.
    let shops =
        |shop| -> Vec<_> { open_by_department(&list, shop).into_iter().flat_map(|(_, g)| g).map(|g| g.shop).collect() };
    assert_eq!(shops(None), [None, Some("Migros".to_owned()), None, None]);
    assert_eq!(shops(Some("m")), [None, None]);
    assert_eq!(validate_list(&list).unwrap(), list);
}

#[test]
fn common_shops_are_suggested_until_they_are_there() {
    let names = suggested_shops(&with_shops());
    assert!(names.contains(&"Metzgerei") && names.contains(&"Baumarkt"));
    assert!(["Coop", "Migros", "Apotheke", "Bäckerei"].iter().all(|name| !names.contains(name)));
    let mut list = create_empty_list();
    for name in suggested_shops(&list) {
        add_shop(&mut list, name, name.into());
    }
    let general: Vec<_> = list.shops.iter().filter(|s| !s.special).map(|s| s.name.as_str()).collect();
    assert_eq!(general, ["Migros", "Coop"]);
    assert!(suggested_shops(&list).is_empty());
}

#[test]
fn what_is_typed_in_a_special_shop_belongs_there() {
    let mut list = with_shops();
    set_shop(&mut list, "Gipfeli", Some("b"));
    add(&mut list, "Aspirin");
    let mut n = 0;
    let already = add_entries_in(&mut list, Some("a"), "2 Pflaster, Gipfeli, Aspirin", || {
        n += 1;
        format!("x{n}")
    });
    assert_eq!(already, ["Aspirin"]);
    let shop = |name| list.shop_of(name).map(|s| s.id.as_str());
    assert_eq!([shop("Pflaster"), shop("Gipfeli"), shop("Aspirin")], [Some("a"), Some("b"), Some("a")]);
    // A supermarket is only one of several places.
    add_entries_in(&mut list, Some("c"), "Milch", || "y".into());
    assert!(list.shop_of("Milch").is_none());
}

#[test]
fn without_its_shop_an_article_is_bought_with_the_rest() {
    let mut list = with_shops();
    add(&mut list, "Pflaster");
    set_shop(&mut list, "Pflaster", Some("a"));
    let (mut mine, theirs) = (list.clone(), list.clone());
    remove_shop(&mut mine, "a");
    assert!(mine.articles.is_empty());
    assert_eq!(sections(&mine, None).len(), 1);
    // Assigned on one device while the shop is removed on the other.
    let mut broken = theirs;
    broken.shops.retain(|s| s.id != "a");
    assert_eq!(broken.shop_of("Pflaster"), None);
    assert_eq!(validate_list(&broken).unwrap().articles[0].shop, None);
    set_special(&mut list, "a", false);
    assert!(list.is_sold_in("Milch", Some("a")));
    set_shop(&mut list, "Pflaster", None);
    assert!(list.shop_of("Pflaster").is_none());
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
