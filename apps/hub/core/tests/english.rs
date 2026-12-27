//! The texts of the home screen in English (a process of its own, see `spaces_core::lang`).

use hub_core::about::topics;
use hub_core::apps;
use hub_core::news::{app_names, count_with_older, news};
use spaces_core::lang::{Lang, set_lang};

#[test]
fn everything_is_there_in_english() {
    let german_apps: Vec<_> = apps().iter().map(|a| a.hint).collect();
    let german_topics = topics();
    let german_news = news();
    set_lang(Lang::English);

    assert!(apps().iter().zip(german_apps).all(|(a, german)| a.hint != german));
    let english = topics();
    assert_eq!(english.len(), german_topics.len());
    for (e, g) in english.iter().zip(&german_topics) {
        assert_ne!(e.title, g.title);
        assert_eq!(e.blocks.len(), g.blocks.len());
        for (e, g) in e.blocks.iter().zip(&g.blocks) {
            assert!(e.text.is_empty() || e.text != g.text, "{}", g.text);
            assert!(e.steps.iter().zip(&g.steps).all(|(e, g)| e != g), "{}", g.heading);
        }
    }

    // Every entry shown is translated, and the count stays the same in both languages.
    let shown = news();
    assert!(!shown.is_empty());
    for (e, g) in shown.iter().zip(&german_news) {
        assert_ne!(e.title, g.title);
        assert_ne!(e.text, g.text);
        assert!(!app_names(e).contains(" und "));
    }
    assert_eq!(count_with_older(shown.len()), german_news.len());
}
