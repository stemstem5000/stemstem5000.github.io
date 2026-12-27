//! A recipe has two parts: the ingredients, one per line, and the preparation
//! as free text. Recipes written before there were two fields are split at
//! their «Zutaten» and «Zubereitung» headings.

pub const MAX_INGREDIENTS_LENGTH: usize = 5_000;

/// The heading without surrounding space and a trailing colon, lower case; None if the line has more.
fn heading(line: &str) -> String {
    let trimmed = line.trim();
    let without_colon = trimmed.strip_suffix(':').unwrap_or(trimmed).trim_end();
    without_colon.to_lowercase()
}

fn is_ingredients_heading(line: &str) -> bool {
    matches!(heading(line).as_str(), "zutaten" | "ingredients")
}

fn is_preparation_heading(line: &str) -> bool {
    matches!(
        heading(line).as_str(),
        "zubereitung"
            | "anleitung"
            | "so geht's"
            | "so gehts"
            | "preparation"
            | "instructions"
            | "method"
            | "directions"
    )
}

/// Splits one recipe text into ingredients and preparation; without both headings everything stays preparation.
pub fn split_recipe(text: &str) -> (String, String) {
    let lines: Vec<&str> = text.split('\n').collect();
    let start = lines.iter().position(|l| is_ingredients_heading(l));
    // `findIndex((line, i) => i > start …)` with start = -1 searches every line.
    let from = start.map_or(0, |s| s + 1);
    let end = lines.iter().enumerate().skip(from).find(|(_, l)| is_preparation_heading(l)).map(|(i, _)| i);
    let (Some(start), Some(end)) = (start, end) else { return (String::new(), text.to_owned()) };
    let intro = lines[..start].join("\n").trim().to_owned(); // e.g. «Für 4 Personen»
    let ingredients = lines[start + 1..end].join("\n").trim().to_owned();
    let joined = [intro, ingredients].into_iter().filter(|s| !s.is_empty()).collect::<Vec<_>>().join("\n");
    (joined, lines[end + 1..].join("\n").trim().to_owned())
}

/// One ingredient line as shown: without a list marker. A line ending in «:» is
/// a heading («Für die Sauce:»), one giving the servings («Für 4 Personen») a note.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum IngredientKind {
    Item,
    Heading,
    Note,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct IngredientLine {
    pub kind: IngredientKind,
    pub text: String,
}

/// Removes a list marker («- », «* », «• », «1. », «2) ») at the start of a trimmed line.
pub fn strip_list_marker(line: &str) -> &str {
    let after = if let Some(rest) = line.strip_prefix(['-', '*', '•']) {
        rest
    } else {
        let digits = line.bytes().take_while(u8::is_ascii_digit).count();
        match line[digits..].strip_prefix(['.', ')']) {
            Some(rest) if digits > 0 => rest,
            _ => return line,
        }
    };
    let trimmed = after.trim_start();
    if trimmed.len() < after.len() { trimmed } else { line }
}

/// «Für 4 Personen», «ergibt ca. 12 Stück», «serves 2».
fn is_servings(text: &str) -> bool {
    let lower = text.to_lowercase();
    let Some(rest) = ["für", "for", "ergibt", "makes", "serves"].iter().find_map(|w| lower.strip_prefix(w)) else {
        return false;
    };
    let after_space = rest.trim_start();
    if after_space.len() == rest.len() {
        return false; // the word must be followed by white space
    }
    let after_ca = match after_space.strip_prefix("ca.") {
        Some(r) if r.starts_with(char::is_whitespace) => r.trim_start(),
        _ => after_space,
    };
    after_ca.starts_with(|c: char| c.is_ascii_digit())
}

pub fn ingredient_lines(ingredients: &str) -> Vec<IngredientLine> {
    ingredients
        .split('\n')
        .map(|line| strip_list_marker(line.trim()))
        .filter(|text| !text.is_empty())
        .map(|text| {
            if let Some(heading) = text.strip_suffix(':') {
                IngredientLine { kind: IngredientKind::Heading, text: heading.to_owned() }
            } else {
                let kind = if is_servings(text) { IngredientKind::Note } else { IngredientKind::Item };
                IngredientLine { kind, text: text.to_owned() }
            }
        })
        .collect()
}

/// The preparation as shown. Written as plain text: a short line ending in «:»
/// is a heading, lines starting with «1.» or «1)» are steps, with «-» bullets.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum PreparationBlock {
    Heading(String),
    /// The numbers as written; the same number again counts on.
    Steps(Vec<(u32, String)>),
    Bullets(Vec<String>),
    /// Lines that belong together, as written.
    Text(String),
}

/// Longer lines ending in «:» are sentences («Nun kommt der wichtigste Teil, nämlich …:»).
const MAX_HEADING_LENGTH: usize = 60;

/// The number of a step and what it says, from a trimmed line.
fn numbered(line: &str) -> Option<(u32, &str)> {
    let digits = line.bytes().take_while(u8::is_ascii_digit).count();
    let text = strip_list_marker(line);
    if digits == 0 || digits > 2 || text.len() == line.len() {
        return None;
    }
    Some((line[..digits].parse().ok()?, text))
}

pub fn preparation_blocks(preparation: &str) -> Vec<PreparationBlock> {
    use PreparationBlock::{Bullets, Heading, Steps, Text};
    let mut blocks: Vec<PreparationBlock> = Vec::new();
    // The number written last and the one shown for it, also across a heading.
    let mut last: Option<(u32, u32)> = None;
    let mut after_gap = true;
    for line in preparation.lines() {
        let line = line.trim();
        if line.is_empty() {
            after_gap = true;
            continue;
        }
        let gap = std::mem::take(&mut after_gap);
        if let Some((written, text)) = numbered(line) {
            let open = matches!(blocks.last(), Some(Steps(_)));
            let shown = match last {
                // «1. 1. 1.»: counts on.
                Some((before, shown)) if open && written == before => Some(shown + 1),
                // A jump further is no step: «10. Dezember».
                Some((before, shown)) if written > before && written <= before + 3 => Some(shown + written - before),
                _ if written <= 1 => Some(written),
                _ => None,
            };
            if let Some(shown) = shown {
                last = Some((written, shown));
                let step = (shown, text.to_owned());
                match blocks.last_mut() {
                    Some(Steps(steps)) if written > 1 || steps.last().is_some_and(|(n, _)| shown == n + 1) => {
                        steps.push(step);
                    }
                    _ => blocks.push(Steps(vec![step])),
                }
                continue;
            }
        } else if strip_list_marker(line).len() < line.len() {
            let text = strip_list_marker(line).to_owned();
            match blocks.last_mut() {
                Some(Bullets(items)) => items.push(text),
                _ => blocks.push(Bullets(vec![text])),
            }
            continue;
        } else if let Some(heading) = line.strip_suffix(':')
            && heading.chars().count() <= MAX_HEADING_LENGTH
        {
            blocks.push(Heading(heading.trim_end().to_owned()));
            continue;
        }
        // Text right below a line belongs to it.
        let above = match blocks.last_mut() {
            _ if gap => None,
            Some(Steps(steps)) => steps.last_mut().map(|(_, text)| text),
            Some(Bullets(items)) => items.last_mut(),
            Some(Text(text)) => Some(text),
            _ => None,
        };
        match above {
            Some(text) => {
                text.push('\n');
                text.push_str(line);
            }
            None => blocks.push(Text(line.to_owned())),
        }
    }
    blocks
}

/// The start of a recipe on one line, for a card: list markers left out, lines joined with « · ».
pub fn recipe_excerpt(recipe: &str, length: usize) -> String {
    let text = recipe
        .split('\n')
        .map(|line| strip_list_marker(line.trim()))
        .filter(|l| !l.is_empty())
        .collect::<Vec<_>>()
        .join(" · ");
    if text.chars().count() > length {
        format!("{} …", text.chars().take(length).collect::<String>().trim_end())
    } else {
        text
    }
}

/// What a card shows of a recipe: the ingredients if there are any, otherwise the start of the preparation.
pub fn card_excerpt(ingredients: &str, recipe: &str) -> String {
    let items: Vec<String> =
        ingredient_lines(ingredients).into_iter().filter(|l| l.kind == IngredientKind::Item).map(|l| l.text).collect();
    if items.is_empty() { recipe_excerpt(recipe, 260) } else { recipe_excerpt(&items.join("\n"), 260) }
}

/// Text cut into plain parts and web addresses, so addresses can become links; nothing else is interpreted.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum TextPart {
    Text(String),
    Link(String),
}

pub fn linked_text(text: &str) -> Vec<TextPart> {
    let mut parts = Vec::new();
    let mut plain_start = 0;
    let mut index = 0;
    while index < text.len() {
        let rest = &text[index..];
        if rest.starts_with("http://") || rest.starts_with("https://") {
            // `https?://[^\s<>"]+[^\s<>".,;:!?)\]]`: greedy, then back off trailing punctuation.
            let end = rest.find(|c: char| c.is_whitespace() || matches!(c, '<' | '>' | '"')).unwrap_or(rest.len());
            let mut url = &rest[..end];
            while let Some(last) = url.chars().last() {
                if matches!(last, '.' | ',' | ';' | ':' | '!' | '?' | ')' | ']') {
                    url = &url[..url.len() - last.len_utf8()];
                } else {
                    break;
                }
            }
            let scheme = if rest.starts_with("https://") { 8 } else { 7 };
            if url.len() > scheme {
                if plain_start < index {
                    parts.push(TextPart::Text(text[plain_start..index].to_owned()));
                }
                parts.push(TextPart::Link(url.to_owned()));
                index += url.len();
                plain_start = index;
                continue;
            }
        }
        index += rest.chars().next().map_or(1, char::len_utf8);
    }
    if plain_start < text.len() {
        parts.push(TextPart::Text(text[plain_start..].to_owned()));
    }
    parts
}
