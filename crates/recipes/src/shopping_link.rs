//! How Kochen and Backen send something to the shopping list: a link that
//! names it. The link holds no recipe, only where it is; Einkaufen reads it
//! with the account signed in there.

/// What is to be put on the shopping list.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ToShopping {
    /// Everything a household has planned from today on.
    Planned { space: String },
    /// One recipe, of the app with this folder (`meals`, `baking`).
    Recipe { app: String, space: String, id: String },
}

const PLANNED: &str = "#geplant=";
const RECIPE: &str = "#rezept=";

/// Ids are letters, digits and hyphens; anything else is no link of ours.
fn is_id(text: &str) -> bool {
    (1..=64).contains(&text.len()) && text.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
}

impl ToShopping {
    pub fn href(&self) -> String {
        match self {
            ToShopping::Planned { space } => format!("/shopping/{PLANNED}{space}"),
            ToShopping::Recipe { app, space, id } => format!("/shopping/{RECIPE}{app}/{space}/{id}"),
        }
    }

    /// Reads the part of an address from «#» on.
    pub fn from_hash(hash: &str) -> Option<Self> {
        if let Some(space) = hash.strip_prefix(PLANNED) {
            return is_id(space).then(|| ToShopping::Planned { space: space.to_owned() });
        }
        let parts: Vec<&str> = hash.strip_prefix(RECIPE)?.split('/').collect();
        match parts.as_slice() {
            [app @ ("meals" | "baking"), space, id] if is_id(space) && is_id(id) => {
                Some(ToShopping::Recipe { app: (*app).to_owned(), space: (*space).to_owned(), id: (*id).to_owned() })
            }
            _ => None,
        }
    }
}
