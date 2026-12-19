use std::collections::HashSet;
use std::path::Path;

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
