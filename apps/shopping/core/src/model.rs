//! What a shopping list consists of.

use serde::{Deserialize, Serialize};
use spaces_core::lang::tr;

/// The department for everything without another one. It always exists.
pub const OTHER: &str = "other";

/// One thing to buy, as it was put on the list. The same article put on the
/// list twice stays two items, only shown as one line (see [`crate::groups`]):
/// so ticking one off in the shop never takes along what somebody at home
/// adds at the same moment.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Item {
    /// Random, so two devices never pick the same one.
    pub id: String,
    pub name: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub amount: Option<f64>,
    /// A unit (`kg`, `Dose`), or free text such as «ein paar» without an amount.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub unit: String,
    /// In the cart.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub done: bool,
    /// A remark for whoever shops: «die grosse Packung».
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub note: String,
    /// The dish it was taken over from; None for what somebody typed.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub origin: Option<Origin>,
}

/// Where an item comes from: a dish, and the line in its recipe.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Origin {
    pub dish: String,
    /// The day it is planned for; None if it was taken from the recipe itself.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub date: Option<String>,
    /// As written in the recipe: nothing gets lost that was not understood.
    pub line: String,
}

/// A planned dish whose ingredients were taken over already.
#[derive(Clone, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct Taken {
    /// The household in Kochen (its space).
    pub plan: String,
    pub date: String,
    pub slot: String,
    /// Another dish on the same day is not taken over yet.
    pub meal: String,
}

/// What the list remembers about an article, for the suggestions and the departments.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Article {
    pub name: String,
    /// Only if somebody chose one; otherwise the built-in catalog decides.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub department: Option<String>,
    /// In how many finished shopping trips it was bought.
    #[serde(default)]
    pub bought: u32,
    /// Always in the house, so not taken over from recipes. Only if somebody
    /// chose it; otherwise [`crate::catalog::STAPLES`] decides.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub staple: Option<bool>,
    /// The shop it is bought in (its id); None for wherever the usual shopping is done.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub shop: Option<String>,
    /// The last days it was bought, oldest first; see [`crate::regular`].
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub dates: Vec<String>,
    /// Bought every so many days, set by hand; 0 for «do not remind». None works it out from the days.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub every: Option<u32>,
    /// There was still enough: do not remind before this day.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub later: Option<String>,
}

impl Article {
    /// Whether somebody decided something about it.
    pub fn is_chosen(&self) -> bool {
        self.department.is_some() || self.staple.is_some() || self.every.is_some() || self.shop.is_some()
    }

    /// Whether there is anything to remember about it.
    pub fn says_something(&self) -> bool {
        self.bought > 0 || self.is_chosen()
    }
}

/// A part of the shop, e.g. «Milch & Käse».
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Department {
    pub id: String,
    pub name: String,
}

impl Department {
    /// The name for the page: one nobody changed is in the language of whoever looks at it.
    pub fn shown_name(&self) -> &str {
        let unchanged = |(id, german, english): &&(&str, &str, &str)| {
            *id == self.id && (*german == self.name || *english == self.name)
        };
        DEFAULT_DEPARTMENTS.iter().find(unchanged).map_or(&self.name, |(_, german, english)| tr(german, english))
    }
}

/// Where something is bought. A supermarket has everything, in its own order
/// of the departments; a pharmacy or bakery only the articles assigned to it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Shop {
    pub id: String,
    pub name: String,
    /// The ids of the departments as they are passed there. One added later
    /// is missing here; [`crate::departments_in`] puts it in its usual place.
    #[serde(default)]
    pub order: Vec<String>,
    /// Not a supermarket: only what is assigned to it.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub special: bool,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ShoppingList {
    pub items: Vec<Item>,
    #[serde(default)]
    pub articles: Vec<Article>,
    /// In the usual order; a shop can have another one.
    pub departments: Vec<Department>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub shops: Vec<Shop>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub taken: Vec<Taken>,
}

/// The departments a new list starts with (id, German and English name);
/// [`crate::catalog`] knows them by their id. The German name is stored.
pub const DEFAULT_DEPARTMENTS: [(&str, &str, &str); 9] = [
    ("produce", "Früchte & Gemüse", "Fruit & vegetables"),
    ("bread", "Brot", "Bread"),
    ("dairy", "Milch, Käse & Eier", "Milk, cheese & eggs"),
    ("meat", "Fleisch & Fisch", "Meat & fish"),
    ("pantry", "Vorrat", "Pantry"),
    ("frozen", "Tiefkühler", "Frozen"),
    ("drinks", "Getränke", "Drinks"),
    ("household", "Haushalt", "Household"),
    (OTHER, "Sonstiges", "Other"),
];

pub fn create_empty_list() -> ShoppingList {
    ShoppingList {
        items: vec![],
        articles: vec![],
        departments: DEFAULT_DEPARTMENTS
            .iter()
            .map(|(id, name, _)| Department { id: (*id).into(), name: (*name).into() })
            .collect(),
        shops: vec![],
        taken: vec![],
    }
}
