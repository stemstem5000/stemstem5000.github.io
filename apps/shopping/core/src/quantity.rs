//! Quantities as people type them («2 l Milch», «500g Mehl», «Eier 6x»), and
//! adding them up. Only what is certain is read; everything else stays text.

use serde::Serialize;
use spaces_core::lang::tr;

/// Stored with its German name, also by those who use the app in English.
struct Unit {
    /// Singular and plural.
    german: [&'static str; 2],
    english: [&'static str; 2],
    /// Other ways to write it, in either language (lower case).
    others: &'static [&'static str],
}

const fn unit(german: [&'static str; 2], english: [&'static str; 2], others: &'static [&'static str]) -> Unit {
    Unit { german, english, others }
}

const UNITS: &[Unit] = &[
    unit(["g", "g"], ["g", "g"], &["gramm", "gr", "gram", "grams"]),
    unit(["kg", "kg"], ["kg", "kg"], &["kilo", "kilogramm", "kilos", "kilogram", "kilograms"]),
    unit(["ml", "ml"], ["ml", "ml"], &["milliliter", "milliliters", "millilitre", "millilitres"]),
    unit(["cl", "cl"], ["cl", "cl"], &["zentiliter", "centilitre", "centilitres", "centiliters"]),
    unit(["dl", "dl"], ["dl", "dl"], &["deziliter", "decilitre", "decilitres", "deciliters"]),
    unit(["l", "l"], ["l", "l"], &["liter", "lt", "litre", "litres", "liters"]),
    unit(["EL", "EL"], ["tbsp", "tbsp"], &["esslöffel", "tbsps", "tbs", "tablespoon", "tablespoons"]),
    unit(["TL", "TL"], ["tsp", "tsp"], &["teelöffel", "kl", "tsps", "teaspoon", "teaspoons"]),
    unit(
        ["Pack", "Pack"],
        ["pack", "packs"],
        &["packung", "packungen", "päckli", "päckchen", "pkg", "pck", "pk", "packet", "packets", "package", "packages"],
    ),
    unit(["Stück", "Stück"], ["piece", "pieces"], &["stk", "stücke", "pc", "pcs"]),
    unit(["Dose", "Dosen"], ["can", "cans"], &["büchse", "büchsen", "tin", "tins"]),
    unit(["Flasche", "Flaschen"], ["bottle", "bottles"], &["fl"]),
    unit(["Glas", "Gläser"], ["jar", "jars"], &["glass", "glasses"]),
    unit(["Becher", "Becher"], ["tub", "tubs"], &["pot", "pots"]),
    unit(["Beutel", "Beutel"], ["bag", "bags"], &["sachet", "sachets"]),
    unit(["Bund", "Bund"], ["bunch", "bunches"], &["bd"]),
    unit(["Tafel", "Tafeln"], ["bar", "bars"], &[]),
    unit(["Netz", "Netze"], ["net", "nets"], &[]),
    unit(["Sack", "Säcke"], ["sack", "sacks"], &[]),
    unit(["Tube", "Tuben"], ["tube", "tubes"], &[]),
    unit(["Kiste", "Kisten"], ["crate", "crates"], &["harass"]),
    unit(["Karton", "Kartons"], ["carton", "cartons"], &["box", "boxes"]),
    unit(["Rolle", "Rollen"], ["roll", "rolls"], &[]),
    unit(["Scheibe", "Scheiben"], ["slice", "slices"], &["tranche", "tranchen"]),
    unit(["Zehe", "Zehen"], ["clove", "cloves"], &[]),
    unit(["Prise", "Prisen"], ["pinch", "pinches"], &[]),
    unit(["Msp", "Msp"], ["knife tip", "knife tips"], &["messerspitze", "messerspitzen"]),
    unit(["Schuss", "Schuss"], ["dash", "dashes"], &["splash", "splashes"]),
    unit(["Spritzer", "Spritzer"], ["squeeze", "squeezes"], &[]),
    unit(["Handvoll", "Handvoll"], ["handful", "handfuls"], &[]),
    unit(["Tasse", "Tassen"], ["cup", "cups"], &[]),
    unit(["Zweig", "Zweige"], ["sprig", "sprigs"], &["zweiglein"]),
    unit(["Blatt", "Blätter"], ["leaf", "leaves"], &[]),
    unit(["Stange", "Stangen"], ["stick", "sticks"], &["stalk", "stalks"]),
    unit(["Würfel", "Würfel"], ["cube", "cubes"], &[]),
    // Only in English recipes.
    unit(["oz", "oz"], ["oz", "oz"], &["ounce", "ounces"]),
    unit(["lb", "lb"], ["lb", "lb"], &["lbs", "pound", "pounds"]),
];

/// Units that can be converted: their base unit and how much of it one is.
fn base_of(unit: &str) -> Option<(&'static str, f64)> {
    match unit {
        "g" => Some(("g", 1.0)),
        "kg" => Some(("g", 1000.0)),
        "oz" => Some(("g", 28.35)),
        "lb" => Some(("g", 453.6)),
        "ml" => Some(("ml", 1.0)),
        "cl" => Some(("ml", 10.0)),
        "dl" => Some(("ml", 100.0)),
        "l" => Some(("ml", 1000.0)),
        // «2 Stück Zwiebeln» and «1 Zwiebel» are three.
        "Stück" => Some(("", 1.0)),
        _ => None,
    }
}

pub(crate) fn known_unit(word: &str) -> Option<&'static str> {
    let word = word.trim_end_matches('.').to_lowercase();
    UNITS
        .iter()
        .find(|u| {
            u.german.iter().chain(&u.english).any(|name| name.to_lowercase() == word)
                || u.others.contains(&word.as_str())
        })
        .map(|u| u.german[0])
}

#[derive(Clone, Debug, Default, PartialEq, Serialize)]
pub struct Quantity {
    pub amount: Option<f64>,
    pub unit: String,
}

/// A fraction written as one character, and what follows it.
fn vulgar(text: &str) -> Option<(f64, &str)> {
    let first = text.chars().next()?;
    let value = match first {
        '½' => 0.5,
        '¼' => 0.25,
        '¾' => 0.75,
        '⅓' => 1.0 / 3.0,
        '⅔' => 2.0 / 3.0,
        _ => return None,
    };
    Some((value, &text[first.len_utf8()..]))
}

/// The number a text starts with and what follows it: «1.5», «1,5», «1/2», «½», «1½», «1 ½».
pub(crate) fn leading_number(text: &str) -> Option<(f64, &str)> {
    let digits = |t: &str| t.bytes().take_while(u8::is_ascii_digit).count();
    let whole = digits(text);
    if whole == 0 {
        return vulgar(text);
    }
    let mut value: f64 = text[..whole].parse().ok()?;
    let rest = &text[whole..];
    if let Some((fraction, rest)) = vulgar(rest.trim_start()) {
        return Some((value + fraction, rest));
    }
    if let Some(after) = rest.strip_prefix(['.', ',']) {
        let decimals = digits(after);
        if decimals > 0 {
            value = format!("{}.{}", &text[..whole], &after[..decimals]).parse().ok()?;
            return Some((value, &after[decimals..]));
        }
    }
    if let Some(after) = rest.strip_prefix('/') {
        let below = digits(after);
        let divisor: f64 = after[..below].parse().ok()?;
        return (divisor > 0.0).then(|| (value / divisor, &after[below..]));
    }
    Some((value, rest))
}

/// A quantity at the start and the text after it. None if it does not clearly
/// start with one: «7up», «3.5% Milch», «2-3 Äpfel».
fn leading_quantity(text: &str) -> Option<(Quantity, &str)> {
    let (amount, rest) = leading_number(text)?;
    if !(amount > 0.0 && amount < 1_000_000.0) {
        return None;
    }
    let spaced = rest.is_empty() || rest.starts_with(char::is_whitespace);
    let rest = rest.trim_start();
    let word = rest.split_whitespace().next().unwrap_or("");
    let after = rest[word.len()..].trim_start();
    if matches!(word, "x" | "X" | "×") {
        return Some((Quantity { amount: Some(amount), unit: String::new() }, after));
    }
    if let Some(unit) = known_unit(word) {
        // "2 cans of tomatoes"
        let after = after.strip_prefix("of ").unwrap_or(after).trim_start();
        return Some((Quantity { amount: Some(amount), unit: unit.into() }, after));
    }
    let clear = spaced && !rest.starts_with(['%', '-', '–', '/', '+', '.', ',']);
    clear.then(|| (Quantity { amount: Some(amount), unit: String::new() }, rest))
}

/// Splits what was typed into the quantity and the article: «2 l Milch», «Milch 2 l», «Milch».
pub fn parse_entry(text: &str) -> (Quantity, String) {
    let text = text.split_whitespace().collect::<Vec<_>>().join(" ");
    if let Some((quantity, name)) = leading_quantity(&text)
        && !name.is_empty()
    {
        return (quantity, name.to_owned());
    }
    // At the end only with a unit or «x»: «Mehl 405» is a name.
    let words: Vec<&str> = text.split(' ').collect();
    for count in [2, 1] {
        if words.len() <= count {
            continue;
        }
        let (name, end) = words.split_at(words.len() - count);
        let end = end.join(" ");
        if let Some((quantity, "")) = leading_quantity(&end)
            && end.ends_with(|c: char| !c.is_numeric())
        {
            return (quantity, name.join(" "));
        }
    }
    (Quantity::default(), text)
}

/// What was typed into a field for the quantity alone: «2 l», «3», or free text such as «ein paar».
pub fn parse_quantity(text: &str) -> Quantity {
    let text = text.split_whitespace().collect::<Vec<_>>().join(" ");
    match leading_quantity(&text) {
        Some((quantity, "")) => quantity,
        Some((quantity, rest)) if quantity.unit.is_empty() => Quantity { unit: rest.to_owned(), ..quantity },
        _ => Quantity { amount: None, unit: text },
    }
}

fn format_number(value: f64) -> String {
    let digits = if value < 0.1 { 3 } else { 2 };
    let text = format!("{value:.digits$}");
    if text.contains('.') { text.trim_end_matches('0').trim_end_matches('.').to_owned() } else { text }
}

pub fn format_quantity(quantity: &Quantity) -> String {
    let Some(amount) = quantity.amount else { return quantity.unit.clone() };
    let number = format_number(amount);
    let unit = UNITS.iter().find(|u| u.german[0] == quantity.unit).map_or(quantity.unit.as_str(), |u| {
        let [one, many] = tr(u.german, u.english);
        if amount > 1.0 { many } else { one }
    });
    if unit.is_empty() { number } else { format!("{number} {unit}") }
}

/// Weights or volumes in different units as one: from a kilo or litre on in that, below in the smaller unit used.
fn converted(total: f64, base: &str, used: &[&str]) -> Quantity {
    let (amount, unit) = match base {
        "g" if total >= 1000.0 => (total / 1000.0, "kg"),
        "ml" if total >= 1000.0 => (total / 1000.0, "l"),
        "ml" if used.contains(&"dl") => (total / 100.0, "dl"),
        _ => (total, base),
    };
    Quantity { amount: Some(amount), unit: unit.into() }
}

/// Adds up the quantities of one article: «700 g», «2 EL + 1 dl». Only weights
/// and volumes are converted, and only where the units differ.
pub fn sum_quantities<'a>(quantities: impl IntoIterator<Item = &'a Quantity>) -> String {
    struct Sum<'a> {
        /// `g` or `ml` for what can be converted, otherwise the unit itself.
        kind: &'a str,
        total: f64,
        used: Vec<&'a str>,
        in_unit: f64,
    }
    let mut sums: Vec<Sum<'a>> = vec![];
    let mut texts: Vec<String> = vec![];
    for quantity in quantities {
        let unit = quantity.unit.as_str();
        let Some(amount) = quantity.amount else {
            if !unit.is_empty() && !texts.iter().any(|t| t == unit) {
                texts.push(unit.to_owned());
            }
            continue;
        };
        let (kind, factor) = base_of(unit).unwrap_or((unit, 1.0));
        let index = sums.iter().position(|s| s.kind == kind).unwrap_or_else(|| {
            sums.push(Sum { kind, total: 0.0, used: vec![], in_unit: 0.0 });
            sums.len() - 1
        });
        let sum = &mut sums[index];
        sum.total += amount * factor;
        sum.in_unit += amount;
        if !sum.used.contains(&unit) {
            sum.used.push(unit);
        }
    }
    sums.iter()
        .map(|sum| match sum.used.as_slice() {
            [unit] => format_quantity(&Quantity { amount: Some(sum.in_unit), unit: (*unit).into() }),
            used => format_quantity(&converted(sum.total, sum.kind, used)),
        })
        .chain(texts)
        .collect::<Vec<_>>()
        .join(" + ")
}
