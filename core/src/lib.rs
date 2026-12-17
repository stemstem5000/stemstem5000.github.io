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
pub const FOOTER: &str = "Budget und Mahlzeitenplan speichern online und verschlüsselt – allein oder geteilt, \
     ohne Passphrase liest niemand mit. Oder als Datei auf deinem Gerät. Der Finanzplan läuft nur lokal."; ohne eure Passphrase kann niemand mitlesen. Ein Zugangslink gilt für alle Apps. \
     Wer lieber nichts online hat, speichert als Datei auf dem eigenen Gerät. Der Finanzplan läuft nur lokal.";
