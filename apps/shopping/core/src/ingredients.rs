//! Reading a line of a recipe as something to buy: «1 grosse Zwiebel, fein
//! gehackt» is one Zwiebel. What is not certain stays as it is written: better
//! two lines on the list than a wrong sum.

use crate::catalog::{article_key, is_known};
use crate::edits::{shortened, split_entries};
use crate::quantity::{Quantity, known_unit, leading_number, parse_entry};
use crate::validation::MAX_NAME_LENGTH;

#[derive(Clone, Debug, PartialEq)]
pub struct Ingredient {
    pub quantity: Quantity,
    pub name: String,
}

/// How something is prepared, at the end of a line: «Zwiebeln fein gehackt».
const PREPARED: &[&str] = &[
    "gehackt",
    "gehackte",
    "gerieben",
    "geschnitten",
    "gewürfelt",
    "gepresst",
    "geschält",
    "halbiert",
    "geviertelt",
    "entkernt",
    "gewaschen",
    "gerüstet",
    "zerdrückt",
    "weich",
    "weiche",
    "flüssig",
    "zerlassen",
    "geschmolzen",
    "kalt",
    "lauwarm",
    "warm",
    "zimmerwarm",
    "abgetropft",
    "verquirlt",
    "verklopft",
    "fein",
    "grob",
    "frisch",
    "optional",
    "evtl",
    "evtl.",
    "dazu",
    "nach",
    "ca.",
    // Not in PREPARED_ENGLISH: "ground ginger" is another article than ginger.
    "ground",
];
/// Where a remark starts: «Petersilie zum Garnieren», «Butter für die Form».
const REMARK: &[&str] = &["zum", "zur", "für", "nach"];
/// «in Ringen», «in feine Streifen geschnitten», but not «Thon in Öl».
const CUTS: &[&str] = &["würfel", "ring", "scheib", "streif", "stück", "schnitz", "rädchen", "stifte", "stängel"];
/// The same in English, at the end or before the article: "2 finely chopped onions".
const PREPARED_ENGLISH: &[&str] = &[
    "chopped",
    "diced",
    "sliced",
    "minced",
    "grated",
    "shredded",
    "crushed",
    "peeled",
    "halved",
    "quartered",
    "pitted",
    "melted",
    "softened",
    "drained",
    "rinsed",
    "washed",
    "beaten",
    "sifted",
    "cubed",
    "trimmed",
    "deseeded",
    "cooked",
    "finely",
    "roughly",
    "coarsely",
    "thinly",
    "freshly",
    "lightly",
    "fresh",
    "ripe",
    "cold",
    "warm",
    "lukewarm",
    "soft",
    "optional",
];
/// Where a remark starts in English: "salt to taste", "butter for the tin", "potatoes cut into cubes".
const REMARK_ENGLISH: &[&str] = &["for", "to", "at", "cut", "plus"];
/// Words that only are in remarks, not in the name of an article.
const LINKING_ENGLISH: &[&str] =
    &["for", "to", "at", "cut", "plus", "into", "in", "with", "without", "if", "until", "on", "from", "or"];
const SIZES_ENGLISH: &[&str] = &["large", "small", "medium", "medium-sized", "big"];
/// Sizes do not matter for how many to buy.
const SIZES: &[&str] = &[
    "gross",
    "grosse",
    "grosser",
    "grosses",
    "klein",
    "kleine",
    "kleiner",
    "kleines",
    "mittelgrosse",
    "mittelgrosser",
    "mittelgrosses",
    "mittlere",
    "mittlerer",
    "mittleres",
];

fn without_parentheses(text: &str) -> String {
    let mut depth = 0;
    let kept: String = text
        .chars()
        .filter(|c| {
            match c {
                '(' => depth += 1,
                ')' if depth > 0 => {
                    depth -= 1;
                    return false;
                }
                _ => {}
            }
            depth == 0
        })
        .collect();
    let kept = kept.split_whitespace().collect::<Vec<_>>().join(" ").replace(" ,", ",");
    // Never closed: rather keep it.
    if depth > 0 || kept.is_empty() { text.to_owned() } else { kept }
}

fn starts_with_number(text: &str) -> bool {
    leading_number(text.trim_start()).is_some()
}

/// Alternatives and sums in one line: nobody can say what is to be bought.
fn is_unclear(text: &str) -> bool {
    text.contains([':', '+'])
        || text.contains(" / ")
        || [" oder ", " or "].iter().any(|or| text.split(or).skip(1).any(starts_with_number))
}

/// Takes away an indefinite start: «ca. 200 g Mehl», «Eine Prise Senf», «etwas Butter».
fn plain_start(text: &str) -> String {
    let words: Vec<&str> = text.split_whitespace().collect();
    let lower: Vec<String> = words.iter().take(2).map(|w| w.to_lowercase()).collect();
    let lower: Vec<&str> = lower.iter().map(String::as_str).collect();
    let after = |count: usize| words[count..].join(" ");
    if words.len() < 2 {
        return text.to_owned();
    }
    match lower.as_slice() {
        ["ca." | "ca" | "circa" | "etwa" | "rund", _] => plain_start(&after(1)),
        ["ein", "wenig" | "bisschen" | "paar"] if words.len() > 2 => after(2),
        ["etwas" | "wenig", _] => after(1),
        ["ein" | "eine" | "einen" | "1", "halbe" | "halber" | "halbes" | "halben"] if words.len() > 2 => {
            format!("0.5 {}", after(2))
        }
        ["ein" | "eine" | "einen", _] => format!("1 {}", after(1)),
        ["about" | "approx." | "approx" | "around", _] => plain_start(&after(1)),
        ["a", "few" | "little" | "bit"] if words.len() > 2 => without_of(&after(2)),
        ["some", _] => after(1),
        ["half", "a" | "an"] if words.len() > 2 => format!("0.5 {}", after(2)),
        ["a" | "an" | "one", _] => format!("1 {}", after(1)),
        _ => text.to_owned(),
    }
}

fn without_of(text: &str) -> String {
    text.strip_prefix("of ").unwrap_or(text).to_owned()
}

/// «2–3 Äpfel», «1 bis 2 EL»: the higher number, so there is enough.
fn upper_end(text: &str) -> String {
    let higher = || {
        let (low, rest) = leading_number(text)?;
        let rest = rest.trim_start();
        let rest = rest
            .strip_prefix(['-', '–'])
            .or_else(|| rest.strip_prefix("bis "))
            .or_else(|| rest.strip_prefix("to "))?
            .trim_start();
        let (high, _) = leading_number(rest)?;
        (high > low).then(|| rest.to_owned())
    };
    higher().unwrap_or_else(|| text.to_owned())
}

/// The article without how it is prepared.
fn plain_name(name: &str) -> String {
    if is_known(name) {
        return name.to_owned();
    }
    let mut words: Vec<&str> = name.split_whitespace().collect();
    let is_cut = |word: &str| CUTS.iter().any(|cut| word.to_lowercase().starts_with(cut));
    let remark = (1..words.len()).find(|&i| {
        REMARK.contains(&words[i])
            || REMARK_ENGLISH.contains(&words[i])
            || (words[i] == "in" && words[i + 1..].iter().any(|w| is_cut(w)))
    });
    if let Some(at) = remark {
        words.truncate(at);
    }
    let is_prepared = |word: &&str| PREPARED.contains(word) || PREPARED_ENGLISH.contains(word);
    while words.len() > 1 && words.last().is_some_and(is_prepared) && !is_known(&words.join(" ")) {
        words.pop();
    }
    if words.len() > 1 && SIZES.contains(&words[0].to_lowercase().as_str()) {
        words.remove(0);
    }
    // "2 large onions", "finely chopped parsley", but "chopped tomatoes" are in a can.
    while words.len() > 1
        && (SIZES_ENGLISH.contains(&words[0]) || PREPARED_ENGLISH.contains(&words[0]))
        && !is_known(&words.join(" "))
    {
        words.remove(0);
    }
    words.join(" ")
}

/// One article with its quantity; None if that is not certain.
fn read_part(text: &str) -> Option<Ingredient> {
    let (mut quantity, mut name) = parse_entry(&upper_end(&plain_start(text)));
    if quantity.amount.is_some() && quantity.unit.is_empty() {
        // «1 kleine Dose Mais», «1 gehäufter EL Zucker»
        let words: Vec<&str> = name.split_whitespace().collect();
        if let [first, second, _, ..] = words.as_slice()
            && first.starts_with(char::is_lowercase)
            // "2 garlic cloves minced"
            && !is_known(first)
            && let Some(unit) = known_unit(second)
        {
            quantity.unit = unit.to_owned();
            name = without_of(&words[2..].join(" "));
        }
    }
    // «2 Dosen à 400 g Tomaten», «3 x 200 g Lachs»
    if starts_with_number(&name) || name.split_whitespace().any(|w| matches!(w, "à" | "je" | "each")) {
        return None;
    }
    let mut name = plain_name(&name);
    // Bought by the bulb, whatever the recipe counts.
    let lower = name.to_lowercase();
    let english = matches!(lower.as_str(), "garlic clove" | "garlic cloves");
    if english || matches!(lower.as_str(), "knoblauchzehe" | "knoblauchzehen") {
        name = if english { "garlic" } else { "Knoblauch" }.to_owned();
        if quantity.amount.is_some() && matches!(quantity.unit.as_str(), "" | "Stück") {
            quantity.unit = "Zehe".to_owned();
        }
    }
    name.contains(char::is_alphabetic).then_some(Ingredient { quantity, name })
}

/// Whether a part after a comma says how to prepare what is before it. Only
/// for lines with small nouns, so mostly English ones.
fn is_remark(entry: &str) -> bool {
    let words: Vec<&str> = entry.split_whitespace().collect();
    let last = words.last().copied().unwrap_or("");
    let participle = (last.ends_with("ed") && !last.ends_with("eed") && last.len() > 3)
        || last.ends_with("ly")
        || (last.starts_with("ge") && (last.ends_with('t') || last.ends_with("en")));
    participle
        || PREPARED.contains(&last)
        || PREPARED_ENGLISH.contains(&last)
        || words.iter().any(|w| LINKING_ENGLISH.contains(w) || REMARK.contains(w))
}

/// Cuts «1 Zwiebel, 2 Zehen Knoblauch und 1 Rüebli» into its articles, and leaves out remarks («, fein gehackt»).
fn parts(text: &str) -> Vec<String> {
    let mut found: Vec<String> = vec![];
    let entries = split_entries(text);
    let small_nouns = entries.first().is_some_and(|e| {
        let name = parse_entry(&plain_start(e)).1;
        name.starts_with(char::is_lowercase)
    });
    for entry in entries {
        // Nouns have a capital letter: small ones say how it is prepared.
        let is_article = starts_with_number(&entry)
            || is_known(&entry)
            || entry.starts_with(char::is_uppercase)
            || (small_nouns && !is_remark(&entry));
        if !found.is_empty() && !is_article {
            continue;
        }
        let (mut rest, mut from) = (entry.as_str(), 0);
        // Both words are as long.
        const AND: usize = " und ".len();
        let next = |text: &str| [" und ", " and "].iter().filter_map(|and| text.find(and)).min();
        while let Some(at) = next(&rest[from..]).map(|at| at + from) {
            let (before, after) = (&rest[..at], &rest[at + AND..]);
            // «Salz und Pfeffer», but not «Mehl und Wasser für den Teig» with one quantity for both.
            let two_known = !starts_with_number(before) && is_known(before) && is_known(&plain_name(after));
            if starts_with_number(after) || two_known {
                found.push(before.to_owned());
                (rest, from) = (after, 0);
            } else {
                from = at + AND;
            }
        }
        found.push(rest.to_owned());
    }
    found
}

/// What a line of a recipe says to buy, for `factor` times the recipe.
pub fn read_ingredients(line: &str, factor: f64) -> Vec<Ingredient> {
    let text = without_parentheses(line);
    if !text.contains(char::is_alphabetic) {
        return vec![];
    }
    let as_written = || {
        // «Saft von 1 Zitrone» cannot be doubled itself, so it is on the list twice.
        let counts = factor != 1.0 && line.contains(|c: char| c.is_numeric());
        let quantity = Quantity { amount: counts.then_some(factor), unit: String::new() };
        vec![Ingredient { quantity, name: shortened(line, MAX_NAME_LENGTH) }]
    };
    if is_unclear(&text) {
        return as_written();
    }
    let read: Option<Vec<Ingredient>> = parts(&text).iter().map(|part| read_part(part)).collect();
    match read {
        // A number that was not understood would be lost when scaling.
        Some(found) if !found.is_empty() => {
            let unread = |i: &Ingredient| i.quantity.amount.is_none() && i.name.contains(|c: char| c.is_numeric());
            if factor != 1.0 && found.iter().any(unread) {
                return as_written();
            }
            found
                .into_iter()
                .map(|i| Ingredient {
                    quantity: Quantity { amount: i.quantity.amount.map(|a| a * factor), ..i.quantity },
                    name: shortened(&i.name, MAX_NAME_LENGTH),
                })
                .collect()
        }
        _ => as_written(),
    }
}

/// The same article in two lines of recipes.
pub fn ingredient_key(ingredient: &Ingredient) -> String {
    article_key(&ingredient.name)
}
