//! Core data model: a recipe book is a list of recipes, nothing more.
//! Fields are camelCase in JSON, like in the other apps.

use serde::{Deserialize, Serialize};
use spaces_core::lang::tr;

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
            Category::Cake => tr("Kuchen", "Cakes"),
            Category::Torte => tr("Torten", "Layer cakes"),
            Category::Cookies => tr("Guetzli & Kleingebäck", "Biscuits & small bakes"),
            Category::Bread => tr("Brot & Zopf", "Bread & Zopf"),
            Category::Savory => tr("Salzig", "Savoury"),
            Category::Dessert => tr("Desserts", "Desserts"),
            Category::Other => tr("Anderes", "Other"),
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
    /// Photos of the ingredients instead of (or next to) the text, e.g. a page of a cookbook.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub ingredient_photos: Vec<String>,
    /// The same for the preparation.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub recipe_photos: Vec<String>,
    /// The star of an own recipe. Ask [`Recipe::is_favorite`], which knows the linked ones too.
    #[serde(default)]
    pub favorite: bool,
    /// Only for a recipe linked to another book (`source`): the star was taken away. It is
    /// out of all lists then, but what belongs to it here stays, should the star come back.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub dropped: bool,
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

impl Recipe {
    /// Shown under «Favoriten». A recipe of another book is here because of its star.
    pub fn is_favorite(&self) -> bool {
        if self.source.is_some() { !self.dropped } else { self.favorite }
    }

    /// Gives or takes the star. A linked recipe leaves the lists without it; note and
    /// «zuletzt gebacken» stay.
    pub fn set_favorite(&mut self, on: bool) {
        if self.source.is_some() {
            self.dropped = !on;
        } else {
            self.favorite = on;
        }
    }

    /// All photos: of the result, the ingredients and the preparation.
    pub fn photo_ids(&self) -> impl Iterator<Item = &String> {
        self.photo_id.iter().chain(&self.ingredient_photos).chain(&self.recipe_photos)
    }

    /// True if ingredients or preparation are there as photos.
    pub fn has_page_photos(&self) -> bool {
        !self.ingredient_photos.is_empty() || !self.recipe_photos.is_empty()
    }
}

/// Where a taken-over recipe comes from, and which version of it is here.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RecipeSource {
    pub space_id: String,
    pub recipe_id: String,
    pub version: u64,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Publication {
    pub recipe_id: String,
    /// The recipe's photo when it was last published, to notice a new one.
    pub photo_id: Option<String>,
    /// The photos of ingredients and preparation at that time, for the same reason.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub ingredient_photos: Vec<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub recipe_photos: Vec<String>,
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
    /// Photos of the ingredients instead of (or next to) the text, e.g. a page of a cookbook.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub ingredient_photos: Vec<String>,
    /// The same for the preparation.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub recipe_photos: Vec<String>,
}

impl SharedRecipe {
    /// True if ingredients or preparation are there as photos.
    pub fn has_page_photos(&self) -> bool {
        !self.ingredient_photos.is_empty() || !self.recipe_photos.is_empty()
    }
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
