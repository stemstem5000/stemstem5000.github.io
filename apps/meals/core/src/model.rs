//! Core data model: everything the user enters. What is due, when a meal was
//! last eaten and the suggestions are derived from it and never stored.
//!
//! Field names and order are those of the stored files (see tests/compat.rs).

use serde::{Deserialize, Serialize};
use spaces_core::lang::tr;

use crate::category::Category;
use crate::dates::IsoDate;

/// How often a meal should come up roughly.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Frequency {
    Often,
    Regular,
    Occasional,
    Rare,
}

/// How much work a meal is.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Effort {
    Quick,
    Normal,
    Elaborate,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Meal {
    pub id: String,
    pub name: String,
    pub frequency: Frequency,
    pub effort: Effort,
    /// Only set if chosen by hand; see [`Meal::shown_category`].
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub category: Option<Category>,
    /// Free labels such as «vegetarisch» or «Fisch»; suggestions avoid the same label on neighbouring days.
    pub tags: Vec<String>,
    /// Slots the meal fits into (e.g. only «Abend»); empty means every slot.
    pub slot_ids: Vec<String>,
    /// False pauses the meal: it stays in the repertoire and history but is not suggested.
    pub active: bool,
    /// When it was last cooked before it appears in the plan, so suggestions start from a sensible point.
    pub last_cooked: Option<IsoDate>,
    pub note: String,
    /// The ingredients, one per line. Plans saved before this field have none.
    #[serde(default)]
    pub ingredients: String,
    /// The preparation as plain text: steps, links.
    #[serde(default)]
    pub recipe: String,
    /// A photo of the dish, kept apart from the plan (see the photo stores).
    #[serde(default)]
    pub photo_id: Option<String>,
    /// Photos of the ingredients instead of (or next to) the text, e.g. a page of a cookbook.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub ingredient_photos: Vec<String>,
    /// The same for the preparation.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub recipe_photos: Vec<String>,
    /// The star of an own meal, never published. Ask [`Meal::is_favorite`], which knows the linked ones too.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub favorite: bool,
    /// Only for a recipe linked to another household (`source`): the star was taken away. It is
    /// out of all lists then, but what belongs to it here stays, should the star come back.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub dropped: bool,
    /// Set for a recipe imported from another household: name, effort, category,
    /// tags, recipe and photo come from there and cannot be changed here.
    #[serde(default)]
    pub source: Option<MealSource>,
    /// Set while this household's own meal is published for the others.
    #[serde(default)]
    pub published: Option<Publication>,
}

impl Meal {
    /// Shown under «Favoriten». A recipe of another household is here because of its star.
    pub fn is_favorite(&self) -> bool {
        if self.source.is_some() { !self.dropped } else { self.favorite }
    }

    /// Gives or takes the star. A linked recipe leaves the lists and suggestions without
    /// it; plan entries, history and planning settings stay.
    pub fn set_favorite(&mut self, on: bool) {
        if self.source.is_some() {
            self.dropped = !on;
        } else {
            self.favorite = on;
        }
    }

    /// May be planned: not paused, and not a linked recipe without its star.
    pub fn can_be_suggested(&self) -> bool {
        self.active && !self.dropped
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

/// Where an imported meal comes from, and which version of it is here.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MealSource {
    pub household_id: String,
    pub recipe_id: String,
    pub version: u64,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Publication {
    pub recipe_id: String,
    /// The meal's photo when it was last published, to notice a new one.
    pub photo_id: Option<String>,
    /// The photos of ingredients and preparation at that time, for the same reason.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub ingredient_photos: Vec<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub recipe_photos: Vec<String>,
}

/// A recipe as one household publishes it for the others.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SharedRecipe {
    pub household_id: String,
    pub recipe_id: String,
    /// Grows with every publication; an imported copy never goes back to a lower one.
    pub version: u64,
    pub name: String,
    pub effort: Effort,
    /// Only set if chosen by hand; see [`SharedRecipe::shown_category`].
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub category: Option<Category>,
    pub tags: Vec<String>,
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

/// A meal of the day, e.g. «Mittag» or «Abend».
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Slot {
    pub id: String,
    pub name: String,
}

impl Slot {
    /// The name for the page: one nobody changed is in the language of whoever looks at it.
    pub fn shown_name(&self) -> &str {
        match self.name.as_str() {
            "Mittag" => tr("Mittag", "Lunch"),
            "Abend" => tr("Abend", "Dinner"),
            name => name,
        }
    }
}

/// A slot that is planned on a weekday, with the most effort that fits on that day.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SlotRule {
    pub slot_id: String,
    pub max_effort: Effort,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Settings {
    /// In the order they happen during the day.
    pub slots: Vec<Slot>,
    /// Seven entries, Monday first: which slots are planned on that weekday.
    pub week: Vec<Vec<SlotRule>>,
    /// How many days ahead the plan reaches.
    pub horizon_days: i64,
    /// A meal is not suggested again within this many days.
    pub min_repeat_days: i64,
}

/// What is in a slot on a day: a meal, eating out (or nothing) or leftovers.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum EntryKind {
    Meal,
    Out,
    Leftovers,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PlanEntry {
    pub date: IsoDate,
    pub slot_id: String,
    pub kind: EntryKind,
    /// Set exactly when kind is «meal».
    pub meal_id: Option<String>,
    /// Pinned entries were chosen by hand; a new suggestion leaves them alone.
    pub pinned: bool,
}

/// Everything in one file. Entries in the past are the history: a meal planned
/// on a past day counts as eaten unless the entry is changed.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct MealPlan {
    pub meals: Vec<Meal>,
    pub settings: Settings,
    pub entries: Vec<PlanEntry>,
}

impl MealPlan {
    pub fn meal(&self, id: &str) -> Option<&Meal> {
        self.meals.iter().find(|m| m.id == id)
    }
}
