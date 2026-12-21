use std::collections::HashSet;
use std::path::Path;

use hub_core::news::NEWS;
use hub_core::{APPS, FOOTER, INSTALL};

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
    assert!(!FOOTER.is_empty());
    assert!(FOOTER.iter().all(|(lead, text)| !lead.is_empty() && !text.is_empty()));
    for app in APPS {
        assert!(!app.name.is_empty() && !app.hint.is_empty());
    }
}

#[test]
fn install_guides_cover_iphone_and_android() {
    assert!(INSTALL.iter().any(|g| g.platform.contains("iPhone")));
    assert!(INSTALL.iter().any(|g| g.platform.contains("Android")));
    assert!(INSTALL.iter().all(|g| !g.steps.is_empty()));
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
