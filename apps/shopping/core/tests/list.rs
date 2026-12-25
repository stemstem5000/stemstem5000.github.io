//! The shopping list: adding, ticking off, departments, suggestions, merging and the local file.

use einkaufen_core::catalog::{article_key, department_of};
use einkaufen_core::storage::document::{
    MAX_REVISIONS, OpenedList, append_revision, create_document, export_list, latest_revision, parse_document,
    read_list_file, restore_revision, serialize_document,
};
use einkaufen_core::*;
use serde_json::json;

const NOW: &str = "2026-12-23T10:00:00.000Z";

/// Adds with ids `<prefix>1`, `<prefix>2` …, as two devices would draw different ones.
fn add_as(list: &mut ShoppingList, prefix: &str, text: &str) -> Vec<String> {
    let mut n = list.items.len();
    add_entries(list, text, || {
        n += 1;
        format!("{prefix}{n}")
    })
}

fn list_with(text: &str) -> ShoppingList {
    let mut list = create_empty_list();
    add_as(&mut list, "a", text);
    list
}

fn shown(list: &ShoppingList, done: bool) -> Vec<String> {
    groups(list, done).into_iter().map(|g| format!("{} {}", g.name, g.quantity).trim().to_owned()).collect()
}

fn department_ids(list: &ShoppingList) -> Vec<&str> {
    list.departments.iter().map(|d| d.id.as_str()).collect()
}

#[test]
fn the_app_keeps_its_spaces_in_its_own_folder() {
    assert_eq!(SPACE_APP.data_dir, "shopping");
    assert_eq!(SPACE_APP.storage_prefix, "einkaufen-app");
}

#[test]
fn a_new_list_is_valid_and_the_catalog_knows_its_departments() {
    let list = create_empty_list();
    assert_eq!(validate_list(&list).unwrap(), list);
    for name in catalog::names() {
        let department = department_of(name).unwrap();
        assert!(department_ids(&list).contains(&department), "{name}: {department}");
    }
}

#[test]
fn several_articles_at_once() {
    assert_eq!(split_entries("Milch, 1,5 l Cola,Brot,, "), ["Milch", "1,5 l Cola", "Brot"]);
    assert_eq!(shown(&list_with("Milch, 1,5 l Cola"), false), ["Milch", "Cola 1.5 l"]);
}

#[test]
fn the_same_article_is_one_line() {
    let mut list = list_with("2 Zwiebeln, 1 Zwiebel, 2 l Milch, 5 dl milch");
    assert_eq!(shown(&list, false), ["Zwiebeln 3", "Milch 2.5 l"]);
    // Without a quantity there is nothing to add.
    assert_eq!(add_as(&mut list, "b", "Milch, Brot"), ["Milch"]);
    assert_eq!(shown(&list, false), ["Zwiebeln 3", "Milch 2.5 l", "Brot"]);
}

#[test]
fn ticking_off_and_finishing() {
    let mut list = list_with("2 Zwiebeln, 1 Zwiebel, Brot");
    set_done(&mut list, &article_key("Zwiebel"), true);
    assert_eq!(shown(&list, false), ["Brot"]);
    assert_eq!(shown(&list, true), ["Zwiebeln 3"]);
    // What is in the cart can be put on the list again.
    add_as(&mut list, "b", "Zwiebeln");
    assert_eq!(shown(&list, false), ["Brot", "Zwiebeln"]);

    finish_shopping(&mut list, "2026-12-23");
    assert_eq!(shown(&list, true), Vec::<String>::new());
    assert_eq!(shown(&list, false), ["Brot", "Zwiebeln"]);
    assert_eq!(list.article("zwiebel").unwrap().bought, 1);
    assert!(list.article("Brot").is_none());
}

#[test]
fn editing_a_line() {
    let mut list = list_with("1 l Milch, 5 dl Milch, Brot");
    let milk = article_key("Milch");
    edit_group(&mut list, &milk, false, "Bio Milch", None);
    assert_eq!(shown(&list, false), ["Bio Milch 1.5 l", "Brot"]);
    edit_group(&mut list, &article_key("Bio Milch"), false, "Bio Milch", Some("3 l"));
    assert_eq!(shown(&list, false), ["Bio Milch 3 l", "Brot"]);
    assert_eq!(list.items.len(), 2);
    edit_group(&mut list, &article_key("Bio Milch"), false, " ", Some(""));
    assert_eq!(shown(&list, false), ["Bio Milch", "Brot"]);
    remove_group(&mut list, &article_key("Brot"), false);
    assert_eq!(shown(&list, false), ["Bio Milch"]);
}

#[test]
fn departments_come_from_the_catalog_until_somebody_moves_an_article() {
    for (name, id) in [
        ("Milch", "dairy"),
        ("Bio Milch", "dairy"),
        ("Milch laktosefrei", "dairy"),
        ("Kokosmilch", "pantry"),
        ("Vollkornbrot", "bread"),
        ("Himbeerjoghurt", "dairy"),
        ("Sesamöl", "pantry"),
        ("Tomate", "produce"),
        ("Gehackte Tomaten", "pantry"),
        ("Geburtstagskarte", OTHER),
    ] {
        assert_eq!(create_empty_list().department_id(name), id, "{name}");
    }
    let mut list = list_with("Geburtstagskarte, Milch");
    set_department(&mut list, "Geburtstagskarte", "household");
    assert_eq!(list.department_id("geburtstagskarte"), "household");
    // Nothing to remember where it is already.
    set_department(&mut list, "Milch", "dairy");
    assert_eq!(list.articles.len(), 1);
    // Without the department, what the catalog says or «Sonstiges».
    remove_department(&mut list, "household");
    assert_eq!(list.department_id("Geburtstagskarte"), OTHER);
    remove_department(&mut list, OTHER);
    assert!(department_ids(&list).contains(&OTHER));
    assert!(validate_list(&list).is_ok());
}

#[test]
fn the_list_follows_the_order_of_the_shop() {
    let mut list = list_with("Bier, Brot, Äpfel, Birnen");
    let order = |list: &ShoppingList| {
        open_by_department(list, None).into_iter().map(|(d, g)| format!("{} {}", d.id, g.len())).collect::<Vec<_>>()
    };
    assert_eq!(order(&list), ["produce 2", "bread 1", "drinks 1"]);
    move_department(&mut list, None, "bread", -1);
    assert_eq!(order(&list), ["bread 1", "produce 2", "drinks 1"]);
    move_department(&mut list, None, "bread", -1);
    assert_eq!(order(&list), ["bread 1", "produce 2", "drinks 1"]);
    // Over several places the others keep their order, in a shop as well.
    let usual = department_ids(&create_empty_list()).into_iter().map(str::to_owned).collect::<Vec<_>>();
    let mut far = create_empty_list();
    add_shop(&mut far, "Coop", "c".into());
    for shop in [None, Some("c")] {
        move_department(&mut far, shop, &usual[0], 3);
        let ids: Vec<String> = departments_in(&far, shop).into_iter().map(|d| d.id).collect();
        assert_eq!(ids[..5], [&usual[1], &usual[2], &usual[3], &usual[0], &usual[4]].map(String::clone));
        move_department(&mut far, shop, &usual[0], -3);
        assert_eq!(departments_in(&far, shop).into_iter().map(|d| d.id).collect::<Vec<_>>(), usual);
    }
    add_department(&mut list, "Metzger", "x".into());
    assert_eq!(department_ids(&list).iter().rev().take(2).collect::<Vec<_>>(), [&OTHER, &"x"]);
}

#[test]
fn suggestions_prefer_what_is_bought_often() {
    let mut list = create_empty_list();
    assert_eq!(suggest(&list, "", 5), Vec::<String>::new());
    assert!(suggest(&list, "mil", 5).contains(&"Milch".to_owned()));
    for _ in 0..2 {
        add_as(&mut list, "a", "Milchreis");
        set_done(&mut list, "milchreis", true);
        finish_shopping(&mut list, "2026-12-23");
    }
    assert_eq!(suggest(&list, "MIL", 5)[..2], ["Milchreis", "Milch"]);
    assert_eq!(frequent(&list, 5), ["Milchreis"]);
    add_as(&mut list, "b", "Milchreis, Milch");
    assert!(!suggest(&list, "mil", 5).iter().any(|s| s == "Milch" || s == "Milchreis"));
    assert!(frequent(&list, 5).is_empty());
    forget_article(&mut list, "milchreis");
    assert!(list.articles.is_empty());
}

#[test]
fn what_is_added_at_home_stays_when_it_is_ticked_off_in_the_shop() {
    let base = list_with("1 l Milch, Brot");
    let (mut shop, mut home) = (base.clone(), base.clone());
    set_done(&mut shop, "milch", true);
    add_as(&mut home, "h", "2 l Milch, Butter");
    for merged in [merge_lists(&base, &shop, &home), merge_lists(&base, &home, &shop)] {
        assert_eq!(shown(&merged, true), ["Milch 1 l"]);
        let mut open = shown(&merged, false);
        open.sort();
        assert_eq!(open, ["Brot", "Butter", "Milch 2 l"]);
        assert!(validate_list(&merged).is_ok());
    }
}

#[test]
fn finishing_keeps_what_others_added_meanwhile() {
    let mut base = list_with("Milch, Brot");
    set_done(&mut base, "milch", true);
    let (mut shop, mut home) = (base.clone(), base.clone());
    finish_shopping(&mut shop, "2026-12-23");
    add_as(&mut home, "h", "Butter");
    set_done(&mut home, "brot", true);
    let merged = merge_lists(&base, &shop, &home);
    assert_eq!(shown(&merged, false), ["Butter"]);
    assert_eq!(shown(&merged, true), ["Brot"]);
    assert_eq!(merged.article("Milch").unwrap().bought, 1);
}

#[test]
fn both_orders_of_departments_survive_a_merge() {
    let base = create_empty_list();
    let (mut mine, mut theirs) = (base.clone(), base.clone());
    move_department(&mut mine, None, "bread", -1);
    rename_department(&mut theirs, "bread", "Bäckerei");
    for merged in [merge_lists(&base, &mine, &theirs), merge_lists(&base, &theirs, &mine)] {
        assert_eq!(merged.departments[0].name, "Bäckerei");
    }
}

#[test]
fn both_remember_the_same_article() {
    let mut base = list_with("Quinoa");
    set_done(&mut base, "quinoa", true);
    let (mut mine, mut theirs) = (base.clone(), base.clone());
    finish_shopping(&mut mine, "2026-12-23");
    finish_shopping(&mut theirs, "2026-12-23");
    let merged = merge_lists(&base, &mine, &theirs);
    assert_eq!(merged.articles.len(), 1);
    assert_eq!(merged.article("Quinoa").unwrap().bought, 1);
}

#[test]
fn validation_reports_paths() {
    let mut list = list_with("Milch, Brot");
    list.items[1].name = " ".into();
    rename_department(&mut list, "bread", "");
    let paths: Vec<_> = validate_list(&list).unwrap_err().into_iter().map(|i| i.path).collect();
    assert_eq!(paths, ["items.1.name", "departments.1.name"]);
    assert!(validate_list_value(json!({ "items": [], "departments": [] })).is_err());
}

#[test]
fn the_file_keeps_versions() {
    let mut document = create_document("Zuhause", list_with("Milch"), "Neu", NOW);
    for n in 0..MAX_REVISIONS + 3 {
        document = append_revision(&document, &list_with(&format!("{} Eier", n + 1)), "", NOW).unwrap();
    }
    assert_eq!(document.revisions.len(), MAX_REVISIONS);
    let read = parse_document(&serialize_document(&document)).unwrap();
    assert_eq!(read, document);
    let oldest = read.revisions[0].clone();
    let restored = restore_revision(&read, oldest.version, NOW).unwrap();
    assert_eq!(latest_revision(&restored).list, oldest.list);
    assert!(parse_document("{}").is_err());
}

#[test]
fn a_downloaded_copy_opens_as_a_new_file() {
    let list = list_with("2 l Milch, Brot");
    let copy = export_list("Zuhause", &list, NOW);
    let Ok(OpenedList::Copy(document)) = read_list_file(&copy, "x.json", NOW) else { panic!("a copy") };
    assert_eq!(document.name, "Zuhause");
    assert_eq!(latest_revision(&document).list, list);
}

#[test]
fn a_remark_belongs_to_the_line() {
    let mut list = list_with("2 l Milch, 1 l Milch, Brot");
    set_note(&mut list, "milch", false, "  nur Bio ");
    assert_eq!(groups(&list, false)[0].note, "nur Bio");
    // What somebody else noted on the same article is not lost.
    list.items[1].note = "die grosse Packung".into();
    assert_eq!(groups(&list, false)[0].note, "nur Bio · die grosse Packung");
    edit_group(&mut list, "milch", false, "Milch", Some("4 l"));
    assert_eq!(groups(&list, false)[0].note, "nur Bio · die grosse Packung");
    assert_eq!(validate_list(&list).unwrap(), list);
    set_note(&mut list, "milch", false, "");
    assert_eq!(groups(&list, false)[0].note, "");
}

#[test]
fn a_remark_and_a_tick_at_the_same_time_both_stay() {
    let base = list_with("Milch");
    let (mut mine, mut theirs) = (base.clone(), base.clone());
    set_note(&mut mine, "milch", false, "nur Bio");
    set_done(&mut theirs, "milch", true);
    let merged = merge_lists(&base, &mine, &theirs);
    assert_eq!((merged.items[0].note.as_str(), merged.items[0].done), ("nur Bio", true));
}
