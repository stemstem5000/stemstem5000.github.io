//! What the home screen shows: the list of apps and the footer note.
//!
//! Plain data without the browser, so tests can check it with `cargo test`.

/// One app on the home screen.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct App {
    /// Name under the icon.
    pub name: &'static str,
    /// Short description under the name.
    pub hint: &'static str,
    /// Address of the app.
    pub href: &'static str,
    /// Icon, relative to the site root (a file in `assets/icons/`).
    pub icon: &'static str,
}

/// The apps, in the order they appear.
pub const APPS: &[App] = &[
    App {
        name: "Budget",
        hint: "Monatsbudget, allein oder geteilt",
        href: "https://stemstem5000.github.io/budget/",
        icon: "./icons/budget.png",
    },
    App {
        name: "Finanzplan",
        hint: "Vermögen & Pension",
        href: "https://stemstem5000.github.io/finance/",
        icon: "./icons/finanzplan.png",
    },
    App {
        name: "Mahlzeitenplan",
        hint: "Essensplan für den Haushalt",
        href: "https://stemstem5000.github.io/meals/",
        icon: "./icons/mahlzeiten.png",
    },
];

/// Note at the bottom of the screen.
pub const FOOTER: &str = "Alle Apps speichern online und verschlüsselt – allein oder geteilt, \
     ohne Passphrase liest niemand mit. Oder als Datei auf deinem Gerät. Ein Zugangslink gilt für alle Apps.";

/// How to put the home screen on a phone's home screen, per platform.
pub struct InstallGuide {
    pub platform: &'static str,
    pub steps: &'static [&'static str],
}

/// Heading of the instructions; they are hidden once the page runs from the home screen.
pub const INSTALL_TITLE: &str = "Auf den Home-Bildschirm";

/// Shown under the instructions.
pub const INSTALL_NOTE: &str = "Ein Symbol genügt: Alle Apps öffnen sich darin, ohne Adressleiste.";

pub const INSTALL: &[InstallGuide] = &[
    InstallGuide {
        platform: "iPhone und iPad (Safari)",
        steps: &[
            "Diese Seite in Safari öffnen.",
            "Unten (iPad: oben) auf «Teilen» tippen, das Quadrat mit dem Pfeil nach oben.",
            "«Zum Home-Bildschirm» wählen; falls es fehlt, in der Liste nach unten scrollen.",
            "Auf «Hinzufügen» tippen.",
        ],
    },
    InstallGuide {
        platform: "Android (Chrome)",
        steps: &[
            "Diese Seite in Chrome öffnen.",
            "Oben rechts auf das Menü ⋮ tippen.",
            "«Zum Startbildschirm hinzufügen» oder «App installieren» wählen.",
            "Mit «Hinzufügen» bzw. «Installieren» bestätigen.",
        ],
    },
];
