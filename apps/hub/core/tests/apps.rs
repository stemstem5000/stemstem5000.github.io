use std::collections::HashSet;
use std::path::Path;

use hub_core::APPS;
use hub_core::about::TOPICS;
use hub_core::news::NEWS;

#[test]
fn names_and_links_are_unique() {
    let names: HashSet<_> = APPS.iter().map(|a| a.name).collect();
    let links: HashSet<_> = APPS.iter().map(|a| a.href).collect();
    assert_eq!(names.len(), APPS.len());
    assert_eq!(links.len(), APPS.len());
}

#[test]
fn links_point_to_the_site_over_https() {
    for app in APPS {
        assert!(app.href.starts_with("https://stemstem5000.github.io/"), "{}", app.href);
        assert!(app.href.ends_with('/'), "{}", app.href);
    }
}

#[test]
fn every_icon_exists() {
    let assets = Path::new(env!("CARGO_MANIFEST_DIR")).join("../assets");
    for app in APPS {
        let file = app.icon.strip_prefix("./").expect("relative icon path");
        assert!(assets.join(file).is_file(), "icon missing: {file}");
    }
}

#[test]
fn texts_are_not_empty() {
    for app in APPS {
        assert!(!app.name.is_empty() && !app.hint.is_empty() && !app.about.is_empty());
    }
    for topic in TOPICS {
        assert!(!topic.title.is_empty() && !topic.hint.is_empty() && !topic.blocks.is_empty());
        for block in topic.blocks {
            assert!(!block.heading.is_empty(), "{}", topic.title);
            assert!(!block.text.is_empty() || !block.steps.is_empty(), "{}", block.heading);
        }
    }
}

#[test]
fn install_guides_cover_iphone_and_android() {
    let guides: Vec<_> = TOPICS.iter().flat_map(|t| t.blocks).filter(|b| !b.steps.is_empty()).collect();
    assert!(guides.iter().any(|g| g.heading.contains("iPhone")));
    assert!(guides.iter().any(|g| g.heading.contains("Android")));
}

#[test]
fn news_are_complete_and_newest_first() {
    assert!(NEWS.is_sorted_by(|a, b| a.date >= b.date));
    let titles: HashSet<_> = NEWS.iter().map(|n| (n.date, n.title)).collect();
    assert_eq!(titles.len(), NEWS.len());
    for news in NEWS {
        assert!(news.date.len() == 10 && news.date.split('-').count() == 3, "{}", news.date);
        assert!(!news.title.is_empty() && !news.text.is_empty(), "{}", news.date);
        let known = news.app == "Alle Apps"
            || news.app.split(" und ").all(|app| app == "Home" || APPS.iter().any(|a| a.name == app));
        assert!(known, "unknown app: {}", news.app);
    }
}

/// The menu in the apps lists the same ones in the same order.
#[test]
fn the_menu_in_the_apps_knows_every_app() {
    let menu: Vec<_> = spaces_core::app::ALL_APPS
        .iter()
        .map(|a| (a.title, format!("https://stemstem5000.github.io{}", a.href())))
        .collect();
    let hub: Vec<_> = APPS.iter().map(|a| (a.name, a.href.to_owned())).collect();
    assert_eq!(menu, hub);
}
