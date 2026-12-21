//! What the home screen shows: the list of apps, how to install them and the footer note.
//!
//! Plain data without the browser, so tests can check it with `cargo test`.

pub mod news;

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
        name: "Finanzen",
        hint: "Vermögen & Pension",
        href: "https://stemstem5000.github.io/finance/",
        icon: "./icons/finanzplan.png",
    },
    App {
        name: "Kochen",
        hint: "Essensplan für den Haushalt",
        href: "https://stemstem5000.github.io/meals/",
        icon: "./icons/mahlzeiten.png",
    },
    App {
        name: "Backen",
        hint: "Backrezepte sammeln",
        href: "https://stemstem5000.github.io/baking/",
        icon: "./icons/backen.png",
    },
];

/// Note at the bottom of the screen: a short lead in bold, then the text.
pub const FOOTER: &[(&str, &str)] = &[
    (
        "Online und verschlüsselt.",
        "Alle Apps speichern deine Daten online, für dich allein oder mit anderen geteilt, zum Beispiel ein \
         gemeinsames Haushaltsbudget. Verschlüsselt wird auf deinem Gerät: Ohne den Schlüssel liest niemand mit, \
         auch GitHub nicht, wo die Daten liegen. Lesbar ist nur der Name eines Bereichs.",
    ),
    (
        "Oder nur auf deinem Gerät.",
        "Jede App arbeitet auch mit einer Datei, die du öffnest und speicherst. Dann wird nichts hochgeladen.",
    ),
    (
        "Ein Zugang für alles.",
        "Du bekommst einen persönlichen Zugangslink. Er gilt für alle Apps; beim ersten Öffnen legst du ein Konto \
         mit Benutzername und Passwort an, auf weiteren Geräten meldest du dich damit an.",
    ),
];

/// How to install the home screen on a phone, per platform.
pub struct InstallGuide {
    pub platform: &'static str,
    pub steps: &'static [&'static str],
}

/// Heading of the instructions; they are hidden once the page runs from the home screen.
pub const INSTALL_TITLE: &str = "Als App aufs Smartphone installieren";

/// Shown above the instructions.
pub const INSTALL_INTRO: &str = "Die Apps sind Web-Apps: Du installierst sie direkt aus dem Browser, ohne App Store \
     und ohne Download. Danach öffnest du sie wie jede andere App über ein Symbol auf dem Home-Bildschirm, im \
     Vollbild ohne Adressleiste. Einmal geöffnet, starten sie auch ohne Internet.";

/// Shown under the instructions.
pub const INSTALL_NOTE: &str = "Es genügt, diese Startseite zu installieren: Von hier aus erreichst du alle Apps. \
     Wer eine App oft braucht, installiert sie auf dieselbe Weise zusätzlich mit eigenem Symbol. Neue Versionen \
     kommen von selbst, ohne Update im App Store.";

pub const INSTALL: &[InstallGuide] = &[
    InstallGuide {
        platform: "iPhone und iPad (Safari)",
        steps: &[
            "Diese Seite in Safari öffnen.",
            "Unten (iPad: oben) auf «Teilen» tippen, das Quadrat mit dem Pfeil nach oben.",
            "«Zum Home-Bildschirm» wählen; falls es fehlt, in der Liste nach unten scrollen.",
            "Falls angezeigt, «Als Web-App öffnen» eingeschaltet lassen, dann auf «Hinzufügen» tippen.",
            "Das Symbol erscheint auf dem Home-Bildschirm.",
        ],
    },
    InstallGuide {
        platform: "Android (Chrome)",
        steps: &[
            "Diese Seite in Chrome öffnen.",
            "Oben rechts auf das Menü ⋮ tippen.",
            "«App installieren» oder «Zum Startbildschirm hinzufügen» wählen.",
            "Mit «Installieren» bzw. «Hinzufügen» bestätigen.",
            "Die App erscheint auf dem Startbildschirm und in der App-Übersicht.",
        ],
    },
];
