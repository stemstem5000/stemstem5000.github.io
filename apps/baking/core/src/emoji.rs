//! A symbol and a colour for a recipe without photo. The first word of the
//! name that matches a rule decides; without one, the category does.

use crate::model::Recipe;

const RULES: &[(&[&str], &str)] = &[
    (&["gipfeli", "croissant"], "🥐"),
    (&["brezel", "bretzel", "laugen"], "🥨"),
    (&["zopf", "baguette", "pariser"], "🥖"),
    (&["pizza", "focaccia", "flammkuchen"], "🍕"),
    (&["wähe", "waehe", "quiche", "tarte", "pie"], "🥧"),
    (&["muffin", "cupcake", "küchlein"], "🧁"),
    (&["donut", "berliner", "krapfen", "fasnacht"], "🍩"),
    (&["waffel"], "🧇"),
    (&["pancake", "pfannkuchen", "crêpe", "crepe"], "🥞"),
    (
        &[
            "guetzli",
            "cookie",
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
    (&["torte", "geburtstag"], "🎂"),
    (&["brot", "bürli", "brötchen", "semmel", "sauerteig"], "🍞"),
    (&["schoko", "schoggi", "brownie"], "🍫"),
    (&["apfel", "äpfel"], "🍎"),
    (&["zitron"], "🍋"),
    (&["erdbeer"], "🍓"),
    (&["kuchen", "cake", "cheesecake"], "🍰"),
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
