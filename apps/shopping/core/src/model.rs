//! What a shopping list consists of.

use serde::{Deserialize, Serialize};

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
}

/// What the list remembers about an article, for the suggestions and the departments.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Article {
    pub name: String,
    /// Only if somebody chose one; otherwise the built-in catalog decides.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub department: Option<String>,
    /// In how many finished shopping trips it was bought.
    #[serde(default)]
    pub bought: u32,
}

/// A part of the shop, e.g. «Milch & Käse».
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Department {
    pub id: String,
    pub name: String,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ShoppingList {
    pub items: Vec<Item>,
    #[serde(default)]
    pub articles: Vec<Article>,
    /// In the order they are passed in the shop.
    pub departments: Vec<Department>,
}

/// The departments a new list starts with; [`crate::catalog`] knows them by their id.
pub const DEFAULT_DEPARTMENTS: [(&str, &str); 9] = [
    ("produce", "Früchte & Gemüse"),
    ("bread", "Brot"),
    ("dairy", "Milch, Käse & Eier"),
    ("meat", "Fleisch & Fisch"),
    ("pantry", "Vorrat"),
    ("frozen", "Tiefkühler"),
    ("drinks", "Getränke"),
    ("household", "Haushalt"),
    (OTHER, "Sonstiges"),
];

pub fn create_empty_list() -> ShoppingList {
    ShoppingList {
        items: vec![],
        articles: vec![],
        departments: DEFAULT_DEPARTMENTS
            .iter()
            .map(|(id, name)| Department { id: (*id).into(), name: (*name).into() })
            .collect(),
    }
}
