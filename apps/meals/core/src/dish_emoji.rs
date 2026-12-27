//! A symbol for a meal without photo, guessed from its name and tags. The word
//! that comes first in the name decides («Omelette mit Salat» is an omelette);
//! if two rules match at the same place, the one listed first wins (ramen
//! before soup). Broad groups such as vegetables only count if nothing else fits.

/// One alternative of a rule. `^` at the start and `$` at the end mark a word
/// boundary there (like `\b` in a JavaScript regular expression); a space
/// followed by `?` makes the space optional («hot ?dog»).
const RULES: &[(&[&str], &str)] = &[
    (
        &[
            "ramen",
            "pho$",
            "nudelsuppe",
            "udon",
            "noodle",
            "soba",
            "pad thai",
            "chow mein",
            "lo mein",
            "mie goreng",
            "dan ?dan",
            "biang",
        ],
        "🍜",
    ),
    (&["sushi", "maki"], "🍣"),
    (&["pizza", "flammkuchen"], "🍕"),
    (&["burger"], "🍔"),
    (&["taco", "burrito", "wrap", "quesadilla", "fajita", "enchilada"], "🌮"),
    (&["dumpling", "gyoza", "maultasche", "ravioli", "pierogi", "momo"], "🥟"),
    (&["eggplant", "aubergine"], "🥦"),
    (&["cheesecake"], "🍰"),
    (&["falafel", "hummus"], "🧆"),
    (&["curry", "dal$", "daal", "dhal", "tikka", "masala"], "🍛"),
    (
        &[
            "spaghetti",
            "pasta",
            "lasagna",
            "macaroni",
            "mac and cheese",
            "mac & cheese",
            "nudel",
            "lasagne",
            "hörnli",
            "magronen",
            "penne",
            "tagliatelle",
            "gnocchi",
            "spätzli",
            "spätzle",
            "carbonara",
            "bolognese",
            "makkaroni",
        ],
        "🍝",
    ),
    (&["crevette", "garnele", "shrimp", "prawn", "seafood", "scampi", "meeresfrücht"], "🍤"),
    (
        &[
            "fish",
            "salmon",
            "tuna",
            "trout",
            "cod$",
            "fisch",
            "lachs",
            "thunfisch",
            "forelle",
            "kabeljau",
            "dorsch",
            "egli",
            "zander",
            "seelachs",
            "sardine",
        ],
        "🐟",
    ),
    (
        &[
            "soup",
            "stew",
            "casserole",
            "suppe",
            "eintopf",
            "minestrone",
            "brühe",
            "gulasch",
            "chili",
            "ragout",
            "bouillon",
        ],
        "🍲",
    ),
    (&["salat", "salad", "bowl"], "🥗"),
    (&["risotto", "reis", "rice", "paella", "pilaw", "biryani", "bibimbap", "nasi goreng", "donburi", "onigiri"], "🍚"),
    (&["pfannkuchen", "crêpe", "crepe", "pancake"], "🥞"),
    (
        &[
            "omelet",
            "scrambled egg",
            "fried egg",
            "rührei",
            "spiegelei",
            "frittata",
            "shakshuka",
            "^ei$",
            "^eier$",
            "^egg",
        ],
        "🍳",
    ),
    (&["poulet", "huhn", "hähnchen", "hühner", "chicken", "turkey", "pute", "truthahn"], "🍗"),
    (&["sausage", "wurst", "cervelat", "hot ?dog", "bratwurst"], "🌭"),
    (
        &[
            "beef",
            "pork",
            "lamb",
            "veal",
            "meat",
            "roast$",
            "ham$",
            "steak",
            "rind",
            "schnitzel",
            "braten",
            "geschnetzelt",
            "fleisch",
            "hackbraten",
            "lamm",
            "schwein",
        ],
        "🥩",
    ),
    (&["fondue chinoise", "hot ?pot"], "🍲"),
    (&["fondue", "raclette", "cheese", "käse"], "🧀"),
    (&["potato", "fries", "kartoffel", "rösti", "gratin", "pommes", "ofenkartoffel"], "🥔"),
    (&["sandwich", "toast", "bread", "brot", "bruschetta"], "🥪"),
    (&["cake", "^pie$", "waffle", "kuchen", "dessert", "tarte", "muffin", "waffel"], "🍰"),
];

/// Only if no rule above fits.
const FALLBACK: &[(&[&str], &str)] = &[(
    &[
        "vegetable",
        "veggie",
        "vegetarian",
        "lentil",
        "bean",
        "chickpea",
        "gemüse",
        "vegetarisch",
        "vegan",
        "tofu",
        "linsen",
        "bohnen",
        "kichererbsen",
    ],
    "🥦",
)];

/// `\w` of JavaScript regular expressions: ASCII letters, digits and underscore.
fn is_word(c: Option<char>) -> bool {
    c.is_some_and(|c| c.is_ascii_alphanumeric() || c == '_')
}

/// The first position where the pattern matches.
fn find(text: &str, pattern: &str) -> Option<usize> {
    let (start_boundary, pattern) = pattern.strip_prefix('^').map_or((false, pattern), |p| (true, p));
    let (end_boundary, pattern) = pattern.strip_suffix('$').map_or((false, pattern), |p| (true, p));
    let variants: Vec<String> = if pattern.contains(" ?") {
        vec![pattern.replace(" ?", " "), pattern.replace(" ?", "")]
    } else {
        vec![pattern.to_owned()]
    };
    variants
        .iter()
        .flat_map(|variant| {
            text.match_indices(variant.as_str()).filter(move |(index, found)| {
                let before = text[..*index].chars().last();
                let after = text[index + found.len()..].chars().next();
                (!start_boundary || !is_word(before)) && (!end_boundary || !is_word(after))
            })
        })
        .map(|(index, _)| index)
        .min()
}

/// The rule matching earliest in the text; ties go to the rule listed first.
fn earliest(rules: &[(&[&str], &'static str)], text: &str) -> Option<&'static str> {
    let mut best: Option<(usize, &'static str)> = None;
    for (patterns, emoji) in rules {
        if let Some(index) = patterns.iter().filter_map(|p| find(text, p)).min()
            && best.is_none_or(|(b, _)| index < b)
        {
            best = Some((index, emoji));
        }
    }
    best.map(|(_, emoji)| emoji)
}

/// The symbol for the meal, or None if nothing fits (then its first letter is shown).
pub fn dish_emoji(name: &str, tags: &[String]) -> Option<&'static str> {
    // The name decides first; tags only if the name says nothing.
    let texts = [name.to_lowercase(), tags.join(" ").to_lowercase()];
    for rules in [RULES, FALLBACK] {
        for text in &texts {
            if let Some(emoji) = earliest(rules, text) {
                return Some(emoji);
            }
        }
    }
    None
}

/// A warm colour per meal, so meals without photo are still told apart at a glance.
pub fn placeholder_hue(name: &str) -> u32 {
    let mut hash: u32 = 0;
    // `for (const char of name) … char.charCodeAt(0)`: the first UTF-16 unit of each code point.
    for c in name.chars() {
        let mut units = [0u16; 2];
        let unit = c.encode_utf16(&mut units)[0];
        hash = (hash * 31 + u32::from(unit)) % 360;
    }
    (hash * 7) % 360
}
