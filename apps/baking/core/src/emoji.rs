//! A symbol and a colour for a recipe without photo. The first word of the
//! name that matches a rule decides; without one, the category does.

use crate::model::Recipe;

const RULES: &[(&[&str], &str)] = &[
    (&["gipfeli", "croissant"], "🥐"),
    (&["brezel", "bretzel", "pretzel", "laugen"], "🥨"),
    (&["zopf", "plait", "baguette", "pariser"], "🥖"),
    (&["pizza", "focaccia", "flammkuchen"], "🍕"),
    (&["cheesecake"], "🍰"),
    (&["wähe", "waehe", "quiche", "tart", "pie"], "🥧"),
    (&["muffin", "cupcake", "küchlein"], "🧁"),
    (&["donut", "doughnut", "berliner", "krapfen", "fasnacht"], "🍩"),
    (&["waffel", "waffle"], "🧇"),
    (&["pancake", "pfannkuchen", "crêpe", "crepe"], "🥞"),
    (
        &[
            "guetzli",
            "cookie",
            "biscuit",
            "cinnamon star",
            "macaroon",
            "keks",
            "mailänderli",
            "brunsli",
            "zimtstern",
            "spitzbub",
            "chräbeli",
            "makrone",
            "macaron",
            "biscotti",
            "plätzchen",
        ],
        "🍪",
    ),
    (&["torte", "geburtstag", "birthday"], "🎂"),
    (&["brot", "bread", "sourdough", "rolls", "bürli", "brötchen", "semmel", "sauerteig"], "🍞"),
    (&["schoko", "chocolate", "schoggi", "brownie"], "🍫"),
    (&["apfel", "äpfel", "apple"], "🍎"),
    (&["zitron", "lemon"], "🍋"),
    (&["erdbeer", "strawberr"], "🍓"),
    (&["kuchen", "cake"], "🍰"),
];

/// The symbol: guessed from the name, else that of the category.
pub fn recipe_emoji(name: &str, recipe: Option<&Recipe>) -> Option<&'static str> {
    let lower = name.to_lowercase();
    let found = RULES
        .iter()
        .filter_map(|(words, emoji)| words.iter().filter_map(|w| lower.find(w)).min().map(|at| (at, *emoji)))
        .min_by_key(|(at, _)| *at)
        .map(|(_, emoji)| emoji);
    found.or_else(|| recipe.map(|r| r.category.emoji()))
}

/// A hue for the coloured placeholder, the same for the same name.
pub fn placeholder_hue(name: &str) -> u32 {
    // Warm colours only: from red over orange to yellow.
    let hash = name.chars().fold(0_u32, |h, c| h.wrapping_mul(31).wrapping_add(c as u32));
    (hash % 50) + 10
}
