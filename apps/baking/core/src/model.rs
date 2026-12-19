//! Core data model: a recipe book is a list of recipes, nothing more.
//! Fields are camelCase in JSON, like in the other apps.

use serde::{Deserialize, Serialize};

use crate::dates::IsoDate;

/// What kind of baking a recipe is; the list can be filtered by it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Category {
    Cake,
    Torte,
    Cookies,
    Bread,
    Savory,
    Dessert,
    Other,
}

pub const CATEGORIES: [Category; 7] = [
    Category::Cake,
    Category::Torte,
    Category::Cookies,
    Category::Bread,
    Category::Savory,
    Category::Dessert,
    Category::Other,
];

impl Category {
    pub fn key(self) -> &'static str {
        match self {
            Category::Cake => "cake",
            Category::Torte => "torte",
            Category::Cookies => "cookies",
            Category::Bread => "bread",
            Category::Savory => "savory",
            Category::Dessert => "dessert",
            Category::Other => "other",
        }
    }

    pub fn from_key(key: &str) -> Option<Category> {
        CATEGORIES.into_iter().find(|c| c.key() == key)
    }

    pub fn label(self) -> &'static str {
        match self {
            Category::Cake => "Kuchen",
            Category::Torte => "Torten",
            Category::Cookies => "Guetzli & Kleingebäck",
            Category::Bread => "Brot & Zopf",
            Category::Savory => "Salzig",
            Category::Dessert => "Desserts",
            Category::Other => "Anderes",
        }
    }

    /// Shown on a recipe without photo.
    pub fn emoji(self) -> &'static str {
        match self {
            Category::Cake => "🍰",
            Category::Torte => "🎂",
            Category::Cookies => "🍪",
            Category::Bread => "🍞",
            Category::Savory => "🥧",
            Category::Dessert => "🍮",
            Category::Other => "🧁",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Recipe {
    pub id: String,
    pub name: String,
    pub category: Category,
    /// Free labels such as «Weihnachten» or «glutenfrei».
    #[serde(default)]
    pub tags: Vec<String>,
    /// What it makes or needs: «Springform Ø 26 cm», «ca. 40 Stück».
    #[serde(default)]
    pub yields: String,
    /// How it is baked: «180 °C Umluft, 35–40 Min.».
    #[serde(default)]
    pub oven: String,
    /// The ingredients, one per line.
    #[serde(default)]
    pub ingredients: String,
    /// The preparation as plain text: steps, links.
    #[serde(default)]
    pub recipe: String,
    #[serde(default)]
    pub note: String,
    /// A photo, kept apart from the book (see the photo stores).
    #[serde(default)]
    pub photo_id: Option<String>,
    #[serde(default)]
    pub favorite: bool,
    /// When it was baked last, set with «Heute gebacken» or by hand.
    #[serde(default)]
    pub last_baked: Option<IsoDate>,
    /// Set for a recipe taken over from another book: name, category, tags,
    /// amounts, recipe and photo come from there and cannot be changed here.
    #[serde(default)]
    pub source: Option<RecipeSource>,
    /// Set while this book's own recipe is published for the others.
    #[serde(default)]
    pub published: Option<Publication>,
}

/// Where a taken-over recipe comes from, and which version of it is here.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RecipeSource {
    pub space_id: String,
    pub recipe_id: String,
    pub version: u64,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Publication {
    pub recipe_id: String,
    /// The recipe's photo when it was last published, to notice a new one.
    pub photo_id: Option<String>,
}

/// A recipe as one book publishes it for the others.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SharedRecipe {
    pub space_id: String,
    pub recipe_id: String,
    /// Grows with every publication; a taken-over copy never goes back to a lower one.
    pub version: u64,
    pub name: String,
    pub category: Category,
    pub tags: Vec<String>,
    pub yields: String,
    pub oven: String,
    pub ingredients: String,
    pub recipe: String,
    pub photo_id: Option<String>,
}

/// Everything in one file or space.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct RecipeBook {
    pub recipes: Vec<Recipe>,
}

impl RecipeBook {
    pub fn recipe(&self, id: &str) -> Option<&Recipe> {
        self.recipes.iter().find(|r| r.id == id)
    }
}
