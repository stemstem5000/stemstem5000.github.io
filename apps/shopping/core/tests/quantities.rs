//! Reading and adding up quantities.

use einkaufen_core::quantity::{Quantity, format_quantity, parse_entry, parse_quantity, sum_quantities};

fn entry(text: &str) -> (String, String) {
    let (quantity, name) = parse_entry(text);
    (format_quantity(&quantity), name)
}

fn sum(quantities: &[&str]) -> String {
    let parsed: Vec<Quantity> = quantities.iter().map(|q| parse_quantity(q)).collect();
    sum_quantities(&parsed)
}

#[test]
fn quantities_before_and_after_the_name() {
    for (typed, quantity, name) in [
        ("Milch", "", "Milch"),
        ("2 l Milch", "2 l", "Milch"),
        ("2 Liter  Milch", "2 l", "Milch"),
        ("Milch 2l", "2 l", "Milch"),
        ("Milch 2 l", "2 l", "Milch"),
        ("500g Mehl", "500 g", "Mehl"),
        ("0,5 kg Mehl", "0.5 kg", "Mehl"),
        ("1½ kg Kartoffeln", "1.5 kg", "Kartoffeln"),
        ("1/2 Kabis", "0.5", "Kabis"),
        ("3 Zwiebeln", "3", "Zwiebeln"),
        ("6x Eier", "6", "Eier"),
        ("Eier 6 x", "6", "Eier"),
        ("2 Dosen Pelati", "2 Dosen", "Pelati"),
        ("1 Dose Pelati", "1 Dose", "Pelati"),
        ("2 päckli Hefe", "2 Pack", "Hefe"),
    ] {
        assert_eq!(entry(typed), (quantity.to_owned(), name.to_owned()), "{typed}");
    }
}

#[test]
fn what_is_not_clearly_a_quantity_stays_in_the_name() {
    for name in ["7up", "3.5% Milch", "2-3 Äpfel", "Mehl 405", "0 Bier", "2 l", "1/0 Brot", "5"] {
        assert_eq!(entry(name), (String::new(), name.to_owned()), "{name}");
    }
}

#[test]
fn a_quantity_alone_may_be_free_text() {
    assert_eq!(parse_quantity("2 l"), Quantity { amount: Some(2.0), unit: "l".into() });
    assert_eq!(parse_quantity("3"), Quantity { amount: Some(3.0), unit: String::new() });
    assert_eq!(parse_quantity("2 grosse"), Quantity { amount: Some(2.0), unit: "grosse".into() });
    assert_eq!(parse_quantity("ein paar"), Quantity { amount: None, unit: "ein paar".into() });
    assert_eq!(parse_quantity("  "), Quantity::default());
}

#[test]
fn a_shown_quantity_reads_back_as_the_same() {
    for text in ["2 l", "0.5 kg", "3", "2 Dosen", "1 Dose", "2 grosse", "ein paar", ""] {
        assert_eq!(format_quantity(&parse_quantity(text)), text);
    }
}

#[test]
fn only_what_is_certain_is_added_up() {
    assert_eq!(sum(&["200 g", "0.5 kg"]), "700 g");
    assert_eq!(sum(&["600 g", "0.5 kg"]), "1.1 kg");
    assert_eq!(sum(&["800 g", "400 g"]), "1200 g");
    assert_eq!(sum(&["2 dl", "100 ml"]), "3 dl");
    assert_eq!(sum(&["5 dl", "1 l"]), "1.5 l");
    assert_eq!(sum(&["1", "2"]), "3");
    assert_eq!(sum(&["2 EL", "1 dl"]), "2 EL + 1 dl");
    assert_eq!(sum(&["1 Dose", "1 Dose"]), "2 Dosen");
    assert_eq!(sum(&["", "2 l"]), "2 l");
    assert_eq!(sum(&["ein paar", "2", "ein paar"]), "2 + ein paar");
    assert_eq!(sum(&["", ""]), "");
}
