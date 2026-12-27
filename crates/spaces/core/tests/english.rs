//! The texts in English. The language is one for the whole program, so these tests have a
//! file, and with it a process, of their own; all others run in German.

use spaces_core::app::ALL_APPS;
use spaces_core::lang::{Lang, lang, set_lang, tr};
use spaces_core::space::copy_name;
use spaces_core::usage::{format_share, format_size};
use spaces_core::{Error, trf};

#[test]
fn texts_are_english_once_chosen() {
    assert_eq!(lang(), Lang::German);
    assert_eq!(tr("Zurück", "Back"), "Zurück");
    set_lang(Lang::English);
    assert_eq!(tr("Zurück", "Back"), "Back");
    let left = 3;
    assert_eq!(trf!("{left} frei von {}", "{left} of {} left", 5), "3 of 5 left");
    assert_eq!(Error::Offline.to_string(), "No connection to GitHub");
    assert_eq!(ALL_APPS[1].title(), "Finances");
    // With a point; the Swiss comma is for German only.
    assert!(format_size(1_500_000.0).contains('.'), "{}", format_size(1_500_000.0));
    assert_eq!(format_share(1.0), "under 0.1 %");
    // Copies count on, whichever language the first was made in.
    let names = |names: &[&str]| names.iter().map(|n| (*n).to_owned()).collect::<Vec<_>>();
    assert_eq!(copy_name("Haushalt", &names(&["Haushalt"])), "Haushalt (copy)");
    assert_eq!(copy_name("Haushalt (Kopie)", &names(&["Haushalt (Kopie)"])), "Haushalt (copy)");
    assert_eq!(copy_name("Haushalt (copy)", &names(&["Haushalt (copy)"])), "Haushalt (copy 2)");
}

#[test]
fn the_browser_decides_without_a_choice() {
    assert_eq!(Lang::of_browser("de-CH"), Lang::German);
    assert_eq!(Lang::of_browser("DE"), Lang::German);
    for other in ["en-GB", "fr-CH", "it", ""] {
        assert_eq!(Lang::of_browser(other), Lang::English);
    }
    assert_eq!(Lang::from_code("en"), Some(Lang::English));
    assert_eq!(Lang::from_code("fr"), None);
}
