//! Reading the dishes of Kochen and the recipes of Backen from the account.

use einkaufen_core::{Dish, all_meals, all_recipes, planned_dishes, published_meal, published_recipe};
use mahlzeiten_core::MealPlan;
use recipes::shopping_link::ToShopping;
use spaces_core::Error;
use spaces_core::lang::tr;
use spaces_core::trf;
use spaces_web::account::{ForeignSpace, read_spaces_of};
use spaces_web::device::load_own_access;
use spaces_web::store::open_data_store_of;
use spaces_web::web_crypto::WebCrypto;

/// The dishes of one household or book.
#[derive(Clone, PartialEq)]
pub struct Source {
    pub title: String,
    /// Only of a household.
    pub planned: Vec<Dish>,
    pub all: Vec<Dish>,
}

#[derive(Clone, PartialEq, Default)]
pub struct Sources {
    pub list: Vec<Source>,
    pub problems: Vec<String>,
}

fn problem(app: &str, name: &str, error: &Error) -> String {
    let name = if name.is_empty() { app.to_owned() } else { format!("{app} («{name}»)") };
    trf!("{name} lässt sich nicht lesen: {error}", "{name} cannot be read: {error}")
}

fn collect<D>(
    app: &str,
    spaces: Vec<ForeignSpace<D>>,
    found: &mut Sources,
    read: impl Fn(&str, &D) -> (Vec<Dish>, Vec<Dish>),
) {
    let several = spaces.len() > 1;
    for space in spaces {
        match space.content {
            Ok(document) => {
                let (planned, all) = read(&space.id, &document);
                let title = if several { format!("{app} · {}", space.name) } else { app.to_owned() };
                found.list.push(Source { title, planned, all });
            }
            Err(error) => found.problems.push(problem(app, &space.name, &error)),
        }
    }
}

/// Reads a recipe somebody published. It is not encrypted, but signed.
async fn load_published(app: &str, space: &str, id: &str) -> Result<Option<Dish>, Error> {
    let token = load_own_access().ok_or_else(|| {
        Error::Other(tr("Dafür musst du angemeldet sein.", "You need to be signed in for this.").into())
    })?;
    if app == "meals" {
        let store = open_data_store_of(&mahlzeiten_core::SPACE_APP, &token);
        let found = mahlzeiten_core::storage::public_recipes::read_recipe(&*store, &WebCrypto, space, id).await?;
        Ok(found.map(|r| published_meal(&r.recipe)))
    } else {
        let store = open_data_store_of(&backen_core::SPACE_APP, &token);
        let found = backen_core::storage::public::read_recipe(&*store, &WebCrypto, space, id).await?;
        Ok(found.map(|r| published_recipe(&r.recipe)))
    }
}

/// Reads what can be chosen, or (`sent`) only the space something was sent from.
pub async fn load(sent: Option<&ToShopping>, today: &str) -> Result<Sources, Error> {
    let mut found = Sources::default();
    if let Some(ToShopping::Published { app, space, id }) = sent {
        let all = load_published(app, space, id).await?.into_iter().collect();
        found.list.push(Source { title: String::new(), planned: vec![], all });
        return Ok(found);
    }
    let (app, only) = match sent {
        None => (None, None),
        Some(ToShopping::Planned { space }) => (Some("meals"), Some(space.as_str())),
        Some(ToShopping::Recipe { app, space, .. } | ToShopping::Published { app, space, .. }) => {
            (Some(app.as_str()), Some(space.as_str()))
        }
    };
    if app.is_none_or(|a| a == "meals") {
        let spaces = read_spaces_of::<MealPlan>(&mahlzeiten_core::SPACE_APP, only).await?;
        collect(tr("Kochen", "Cooking"), spaces, &mut found, |id, plan| {
            (planned_dishes(plan, id, today), all_meals(plan))
        });
    }
    if app.is_none_or(|a| a == "baking") {
        let spaces = read_spaces_of::<backen_core::RecipeBook>(&backen_core::SPACE_APP, only).await?;
        collect(tr("Backen", "Baking"), spaces, &mut found, |_, book| (vec![], all_recipes(book)));
    }
    Ok(found)
}

/// What was sent, picked out of what was read; the error says why there is none.
pub fn pick(found: Sources, sent: &ToShopping) -> Result<Vec<Dish>, String> {
    if found.list.is_empty() {
        let missing = || {
            tr("Das Rezept ist in deinem Konto nicht zu finden.", "The recipe cannot be found in your account.")
                .to_owned()
        };
        return Err(found.problems.into_iter().next().unwrap_or_else(missing));
    }
    match sent {
        ToShopping::Planned { .. } => {
            let planned: Vec<Dish> = found.list.into_iter().flat_map(|s| s.planned).collect();
            if planned.is_empty() {
                Err(tr("Ab heute ist nichts geplant.", "Nothing is planned from today on.").into())
            } else {
                Ok(planned)
            }
        }
        ToShopping::Recipe { id, .. } | ToShopping::Published { id, .. } => {
            match found.list.into_iter().flat_map(|s| s.all).find(|d| d.id == *id) {
                Some(dish) if dish.has_ingredients() => Ok(vec![dish]),
                Some(_) => {
                    Err(tr("Das Rezept hat keine Zutaten als Text.", "The recipe has no ingredients as text.").into())
                }
                None => Err(tr("Das Rezept gibt es nicht mehr.", "The recipe no longer exists.").into()),
            }
        }
    }
}

/// What to say when reading failed.
pub fn load_problem(error: &Error) -> String {
    match error {
        Error::Offline => tr(
            "Dafür braucht es eine Verbindung. Versuch es später noch einmal.",
            "This needs a connection. Please try again later.",
        )
        .into(),
        error => error.to_string(),
    }
}
