//! What kind of dish a meal is, to filter the lists by. Usually nobody has to
//! choose it: it follows from the name and tags, like the symbol of a meal
//! without photo. Only a category chosen by hand is stored.

use serde::{Deserialize, Serialize};
use spaces_core::lang::tr;

use crate::dish_emoji::dish_emoji;
use crate::model::{Meal, SharedRecipe};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Category {
    Pasta,
    Rice,
    Meat,
    Fish,
    Veggie,
    Soup,
    Salad,
    Cheese,
    Handheld,
    Sweet,
    Other,
}

pub const CATEGORIES: [Category; 11] = [
    Category::Pasta,
    Category::Rice,
    Category::Meat,
    Category::Fish,
    Category::Veggie,
    Category::Soup,
    Category::Salad,
    Category::Cheese,
    Category::Handheld,
    Category::Sweet,
    Category::Other,
];

impl Category {
    pub fn key(self) -> &'static str {
        match self {
            Category::Pasta => "pasta",
            Category::Rice => "rice",
            Category::Meat => "meat",
            Category::Fish => "fish",
            Category::Veggie => "veggie",
            Category::Soup => "soup",
            Category::Salad => "salad",
            Category::Cheese => "cheese",
            Category::Handheld => "handheld",
            Category::Sweet => "sweet",
            Category::Other => "other",
        }
    }

    pub fn from_key(key: &str) -> Option<Category> {
        CATEGORIES.into_iter().find(|c| c.key() == key)
    }

    pub fn label(self) -> &'static str {
        match self {
            Category::Pasta => tr("Pasta & Nudeln", "Pasta & noodles"),
            Category::Rice => tr("Reis & Curry", "Rice & curry"),
            Category::Meat => tr("Fleisch & Poulet", "Meat & chicken"),
            Category::Fish => tr("Fisch & Meeresfrüchte", "Fish & seafood"),
            Category::Veggie => tr("Gemüse & Eier", "Vegetables & eggs"),
            Category::Soup => tr("Suppen & Eintöpfe", "Soups & stews"),
            Category::Salad => tr("Salate & Bowls", "Salads & bowls"),
            Category::Cheese => tr("Käse & Kartoffeln", "Cheese & potatoes"),
            Category::Handheld => tr("Pizza, Burger & Co.", "Pizza, burgers & co."),
            Category::Sweet => tr("Süsses", "Sweet"),
            Category::Other => tr("Anderes", "Other"),
        }
    }

    pub fn emoji(self) -> &'static str {
        match self {
            Category::Pasta => "🍝",
            Category::Rice => "🍛",
            Category::Meat => "🥩",
            Category::Fish => "🐟",
            Category::Veggie => "🥦",
            Category::Soup => "🍲",
            Category::Salad => "🥗",
            Category::Cheese => "🧀",
            Category::Handheld => "🍕",
            Category::Sweet => "🥞",
            Category::Other => "🍽",
        }
    }
}

/// The category that follows from the name, or from the tags if the name says nothing.
pub fn guess_category(name: &str, tags: &[String]) -> Category {
    // Its symbol is a pot, but it is not a soup.
    if name.to_lowercase().contains("chinoise") {
        return Category::Meat;
    }
    match dish_emoji(name, tags) {
        Some("🍝" | "🍜" | "🥟") => Category::Pasta,
        Some("🍛" | "🍚") => Category::Rice,
        Some("🥩" | "🍗" | "🌭") => Category::Meat,
        Some("🐟" | "🍤" | "🍣") => Category::Fish,
        Some("🥦" | "🍳") => Category::Veggie,
        Some("🍲") => Category::Soup,
        Some("🥗") => Category::Salad,
        Some("🧀" | "🥔") => Category::Cheese,
        Some("🍕" | "🍔" | "🌮" | "🧆" | "🥪") => Category::Handheld,
        Some("🥞" | "🍰") => Category::Sweet,
        _ => Category::Other,
    }
}

impl Meal {
    /// The category chosen by hand, else the guessed one.
    pub fn shown_category(&self) -> Category {
        self.category.unwrap_or_else(|| guess_category(&self.name, &self.tags))
    }
}

impl SharedRecipe {
    /// The category chosen by its household, else the guessed one.
    pub fn shown_category(&self) -> Category {
        self.category.unwrap_or_else(|| guess_category(&self.name, &self.tags))
    }
}
