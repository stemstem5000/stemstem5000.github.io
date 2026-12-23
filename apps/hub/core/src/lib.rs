//! What the home screen shows: the list of apps, what is new and what there is to know about them.
//!
//! Plain data without the browser, so tests can check it with `cargo test`.

pub mod about;
pub mod news;

/// One app on the home screen.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct App {
    /// Name under the icon.
    pub name: &'static str,
    /// Short description under the name.
    pub hint: &'static str,
    /// What it does, for the page about the apps.
    pub about: &'static str,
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
        about: "Stellt Einkommen und Ausgaben gegenüber und zeigt sofort, ob dein Budget aufgeht, wie viel noch frei ist und wohin das meiste Geld geht.",
        href: "https://stemstem5000.github.io/budget/",
        icon: "./icons/budget.png",
    },
    App {
        name: "Finanzen",
        hint: "Vermögen & Pension",
        about: "Zeigt, wie sich dein Vermögen entwickelt und ob es mit AHV und Pensionskasse fürs Alter reicht. Mit Szenarien für gute und schlechte Zeiten, auch wenn du schon pensioniert bist.",
        href: "https://stemstem5000.github.io/finance/",
        icon: "./icons/finanzplan.png",
    },
    App {
        name: "Kochen",
        hint: "Essensplan für den Haushalt",
        about: "Sammelt eure Gerichte und schlägt vor, was es wann zu essen gibt. Rezepte könnt ihr veröffentlichen und die der anderen nutzen.",
        href: "https://stemstem5000.github.io/meals/",
        icon: "./icons/mahlzeiten.png",
    },
    App {
        name: "Backen",
        hint: "Backrezepte sammeln",
        about: "Dein Rezeptbuch für Kuchen, Brot und Guetzli, mit Fotos, Kategorien und Notizen. Allein, gemeinsam oder mit veröffentlichten Rezepten der anderen.",
        href: "https://stemstem5000.github.io/baking/",
        icon: "./icons/backen.png",
    },
    App {
        name: "Einkaufen",
        hint: "Gemeinsame Einkaufsliste",
        about: "Eine Einkaufsliste für alle im Haushalt, sortiert nach Abteilung. Im Laden hakst du ab, auch ohne Empfang, und siehst, was die anderen noch dazuschreiben.",
        href: "https://stemstem5000.github.io/shopping/",
        icon: "./icons/einkaufen.png",
    },
];
