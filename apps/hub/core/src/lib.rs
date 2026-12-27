//! What the home screen shows: the list of apps, what is new and what there is to know about them.
//!
//! Plain data without the browser, so tests can check it with `cargo test`.
use spaces_core::lang::tr;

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
    /// Its path on the site.
    pub href: &'static str,
    /// Icon, relative to the site root (a file in `assets/icons/`).
    pub icon: &'static str,
}

/// The apps, in the order they appear.
pub fn apps() -> [App; 5] {
    [
        App {
            name: tr("Budget", "Budget"),
            hint: tr("Monatsbudget, allein oder geteilt", "Monthly budget, alone or shared"),
            about: tr(
                "Stellt Einkommen und Ausgaben gegenüber und zeigt sofort, ob dein Budget aufgeht, wie viel noch frei ist und wohin das meiste Geld geht.",
                "Compares income and spending and shows at once whether your budget adds up, how much is left and where most of the money goes.",
            ),
            href: "/budget/",
            icon: "./icons/budget.png",
        },
        App {
            name: tr("Finanzen", "Finances"),
            hint: tr("Vermögen & Pension", "Wealth & retirement"),
            about: tr(
                "Zeigt, wie sich dein Vermögen entwickelt und ob es mit AHV und Pensionskasse fürs Alter reicht. Mit Szenarien für gute und schlechte Zeiten, auch wenn du schon pensioniert bist.",
                "Shows how your wealth develops and whether it is enough for old age together with AHV and pension fund. With scenarios for good and bad times, also if you are already retired.",
            ),
            href: "/finance/",
            icon: "./icons/finanzplan.png",
        },
        App {
            name: tr("Kochen", "Cooking"),
            hint: tr("Essensplan für den Haushalt", "Meal plan for the household"),
            about: tr(
                "Sammelt eure Gerichte und schlägt vor, was es wann zu essen gibt. Rezepte könnt ihr veröffentlichen und die der anderen nutzen.",
                "Collects your dishes and suggests what to eat when. You can publish recipes and use those of others.",
            ),
            href: "/meals/",
            icon: "./icons/mahlzeiten.png",
        },
        App {
            name: tr("Backen", "Baking"),
            hint: tr("Backrezepte sammeln", "Collect baking recipes"),
            about: tr(
                "Dein Rezeptbuch für Kuchen, Brot und Guetzli, mit Fotos, Kategorien und Notizen. Allein, gemeinsam oder mit veröffentlichten Rezepten der anderen.",
                "Your recipe book for cakes, bread and biscuits, with photos, categories and notes. Alone, together or with published recipes of others.",
            ),
            href: "/baking/",
            icon: "./icons/backen.png",
        },
        App {
            name: tr("Einkaufen", "Shopping"),
            hint: tr("Gemeinsame Einkaufsliste", "Shared shopping list"),
            about: tr(
                "Eine Einkaufsliste für alle im Haushalt, sortiert nach Abteilung. Im Laden hakst du ab, auch ohne Empfang, und siehst, was die anderen noch dazuschreiben.",
                "A shopping list for everyone in the household, sorted by department. In the shop you tick things off, even without reception, and see what the others are adding.",
            ),
            href: "/shopping/",
            icon: "./icons/einkaufen.png",
        },
    ]
}
