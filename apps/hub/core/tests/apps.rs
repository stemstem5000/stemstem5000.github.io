use std::collections::HashSet;
use std::path::Path;

use hub_core::about::topics;
use hub_core::apps;
use hub_core::news::news;

#[test]
fn names_and_links_are_unique() {
    let names: HashSet<_> = apps().iter().map(|a| a.name).collect();
    let links: HashSet<_> = apps().iter().map(|a| a.href).collect();
    assert_eq!(names.len(), apps().len());
    assert_eq!(links.len(), apps().len());
}

#[test]
fn links_are_folders_of_the_site() {
    for app in apps() {
        assert!(app.href.starts_with('/'), "{}", app.href);
        assert!(app.href.ends_with('/'), "{}", app.href);
    }
}

#[test]
fn every_icon_exists() {
    let assets = Path::new(env!("CARGO_MANIFEST_DIR")).join("../assets");
    for app in apps() {
        let file = app.icon.strip_prefix("./").expect("relative icon path");
        assert!(assets.join(file).is_file(), "icon missing: {file}");
    }
}

#[test]
fn texts_are_not_empty() {
    for app in apps() {
        assert!(!app.name.is_empty() && !app.hint.is_empty() && !app.about.is_empty());
    }
    for topic in topics() {
        assert!(!topic.title.is_empty() && !topic.hint.is_empty() && !topic.blocks.is_empty());
        for block in topic.blocks {
            assert!(!block.heading.is_empty(), "{}", topic.title);
            assert!(!block.text.is_empty() || !block.steps.is_empty(), "{}", block.heading);
        }
    }
}

#[test]
fn install_guides_cover_iphone_and_android() {
    let guides: Vec<_> = topics().into_iter().flat_map(|t| t.blocks).filter(|b| !b.steps.is_empty()).collect();
    assert!(guides.iter().any(|g| g.heading.contains("iPhone")));
    assert!(guides.iter().any(|g| g.heading.contains("Android")));
}

#[test]
fn news_are_complete_and_newest_first() {
    assert!(news().is_sorted_by(|a, b| a.date >= b.date));
    let titles: HashSet<_> = news().iter().map(|n| (n.date, n.title)).collect();
    assert_eq!(titles.len(), news().len());
    for news in news() {
        assert!(news.date.len() == 10 && news.date.split('-').count() == 3, "{}", news.date);
        assert!(!news.title.is_empty() && !news.text.is_empty(), "{}", news.date);
        let known = news.app == "Alle Apps"
            || news.app.split(" und ").all(|app| app == "Home" || apps().iter().any(|a| a.name == app));
        assert!(known, "unknown app: {}", news.app);
    }
}

/// The menu in the apps lists the same ones in the same order.
#[test]
fn the_menu_in_the_apps_knows_every_app() {
    let menu: Vec<_> = spaces_core::app::ALL_APPS.iter().map(|a| (a.title, a.href())).collect();
    let hub: Vec<_> = apps().iter().map(|a| (a.name, a.href.to_owned())).collect();
    assert_eq!(menu, hub);
}
