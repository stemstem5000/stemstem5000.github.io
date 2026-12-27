//! The list in English. In a file of its own, because the language is one for the whole process.

use einkaufen_core::catalog::{self, article_key, department_of, is_known};
use einkaufen_core::ingredients::read_ingredients;
use einkaufen_core::quantity::{format_quantity, parse_entry};
use einkaufen_core::{add_entries, create_empty_list, groups, suggest, suggested_shops};
use spaces_core::lang::{Lang, set_lang};

fn read(line: &str) -> Vec<String> {
    set_lang(Lang::English);
    read_ingredients(line, 1.0)
        .iter()
        .map(|i| format!("{} {}", format_quantity(&i.quantity), i.name).trim().to_owned())
        .collect()
}

#[test]
fn reads_english_lines() {
    for (line, expected) in [
        ("2 large onions, finely chopped", vec!["2 onions"]),
        ("2 finely chopped onions", vec!["2 onions"]),
        ("1 onion, 2 cloves of garlic and 1 carrot", vec!["1 onion", "2 cloves garlic", "1 carrot"]),
        ("2 garlic cloves, minced", vec!["2 cloves garlic"]),
        ("2 garlic cloves minced", vec!["2 cloves garlic"]),
        ("1 can of chopped tomatoes", vec!["1 can chopped tomatoes"]),
        ("2 tins (400 g each) chickpeas, drained", vec!["2 cans chickpeas"]),
        ("1 heaped tbsp sugar", vec!["1 tbsp sugar"]),
        ("salt and pepper", vec!["salt", "pepper"]),
        ("salt to taste", vec!["salt"]),
        ("pepper, freshly ground", vec!["pepper"]),
        ("freshly ground black pepper", vec!["ground black pepper"]),
        ("200 g butter, at room temperature", vec!["200 g butter"]),
        ("400 g potatoes, cut into cubes", vec!["400 g potatoes"]),
        ("a pinch of salt", vec!["1 pinch salt"]),
        ("half a lemon", vec!["0.5 lemon"]),
        ("some fresh basil", vec!["basil"]),
        ("1 to 2 tablespoons olive oil", vec!["2 tbsp olive oil"]),
        ("1 1/2 cups of flour", vec!["1 1/2 cups of flour"]),
        ("1½ cups flour", vec!["1.5 cups flour"]),
        ("cumin, dried oregano", vec!["cumin", "dried oregano"]),
        ("1 pound ground beef", vec!["1 lb ground beef"]),
        ("2 cans 400 g each tomatoes", vec!["2 cans 400 g each tomatoes"]),
    ] {
        assert_eq!(read(line), expected, "{line}");
    }
}

#[test]
fn german_lines_are_still_read() {
    assert_eq!(read("2 grosse Zwiebeln, fein gehackt"), ["2 Zwiebeln"]);
    assert_eq!(read("1 zwiebel, geraffelt"), ["1 zwiebel"]);
}

#[test]
fn both_languages_are_one_article() {
    set_lang(Lang::English);
    let mut list = create_empty_list();
    let mut next = 0;
    add_entries(&mut list, "2 Zwiebeln, 3 onions, 1 Dose Mais, 2 cans of corn, 1 lb Mehl, 500 g flour", || {
        next += 1;
        next.to_string()
    });
    let lines: Vec<(String, String)> = groups(&list, false).into_iter().map(|g| (g.name, g.quantity)).collect();
    let line = |name: &str, quantity: &str| (name.to_owned(), quantity.to_owned());
    assert_eq!(lines, [line("Zwiebeln", "5"), line("Mais", "3 cans"), line("Mehl", "953.6 g")]);
    // Stored alike, whoever wrote it.
    assert_eq!(parse_entry("2 cans of corn").0.unit, "Dose");
}

#[test]
fn knows_departments_in_english() {
    for (name, department) in [
        ("onions", "produce"),
        ("Greek yogurt", "dairy"),
        ("ice cream", "frozen"),
        ("sesame oil", "pantry"),
        ("toilet paper", "household"),
        ("organic milk", "dairy"),
        ("red wine", "drinks"),
    ] {
        assert_eq!(department_of(name), Some(department), "{name}");
    }
    // An English word is never the end of a German one.
    assert_ne!(department_of("Erdbeer"), Some("drinks"));
}

#[test]
fn every_english_name_belongs_to_one_article() {
    set_lang(Lang::English);
    let names: Vec<&str> = catalog::names().collect();
    assert!(names.len() > 200, "{}", names.len());
    let mut keys: Vec<String> = names.iter().map(|n| article_key(n)).collect();
    assert!(names.iter().all(|n| is_known(n)));
    keys.sort();
    let all = keys.len();
    keys.dedup();
    assert_eq!(keys.len(), all, "two articles share an English name");
}

#[test]
fn suggestions_departments_and_shops_are_english() {
    set_lang(Lang::English);
    let list = create_empty_list();
    assert_eq!(suggest(&list, "oni", 3), ["Onions", "Spring onions"]);
    // Stored in German, shown in the language of whoever looks at it.
    assert_eq!(list.departments[0].name, "Früchte & Gemüse");
    assert_eq!(list.departments[0].shown_name(), "Fruit & vegetables");
    assert!(suggested_shops(&list).contains(&"Pharmacy"));
    assert!(list.is_staple("olive oil") && list.is_staple("ground black pepper") && !list.is_staple("tuna in oil"));
    assert!(list.staples().contains(&"Olive oil".to_owned()));
}
