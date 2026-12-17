//! What differs between the apps: names, storage keys, the data repository and
//! the admin key. Each app sets it once at start with [`configure`].

use std::cell::Cell;

use spaces_core::PublicJwk;

/// How the app talks about a space, e.g. «Haushalt» in the meal planner.
#[derive(Clone, Copy, Debug)]
pub struct Words {
    /// «Haushalt», «Bereich»
    pub space: &'static str,
    /// «Haushalte», «Bereiche»
    pub spaces: &'static str,
    /// Genitive with article: «eures Haushalts», «des Bereichs»
    pub of_space: &'static str,
    /// What is kept, with article (accusative): «euren Plan», «das Budget»
    pub content: &'static str,
    /// A name for a new space, as an example: «WG Bern», «Budget Familie»
    pub example: &'static str,
    /// Demonstrative, nominative: «Dieser Haushalt», «Dieses Budget»
    pub this_space: &'static str,
    /// Accusative, for «… anfragen»: «einen neuen Haushalt», «ein neues Budget»
    pub a_new_space: &'static str,
    /// Accusative, for a heading: «Weiteren Haushalt», «Weiteres Budget»
    pub another_space: &'static str,
}

#[derive(Clone, Copy, Debug)]
pub struct SpaceApp {
    /// Shown in headers and share sheets, e.g. «Mahlzeitenplan».
    pub title: &'static str,
    /// Prefix of every key in local storage and name of the IndexedDB database, e.g. `meal-plan-app`.
    pub storage_prefix: &'static str,
    pub repo_owner: &'static str,
    /// One data repository for all apps; each keeps its files in its own folder (e.g. `meals`).
    pub repo_name: &'static str,
    /// The app's folder in the data repository, without slashes.
    pub data_dir: &'static str,
    /// Signed with the registry, so one app never accepts another's (e.g. `meal-plan-registry`).
    pub registry_format: &'static str,
    /// Public half of the admin key (JWK coordinates `x`, `y`).
    pub admin_key: (&'static str, &'static str),
    pub words: Words,
}

impl SpaceApp {
    pub fn key(&self, name: &str) -> String {
        format!("{}:{name}", self.storage_prefix)
    }

    pub fn admin_public_key(&self) -> PublicJwk {
        PublicJwk { kty: "EC".into(), crv: "P-256".into(), x: self.admin_key.0.into(), y: self.admin_key.1.into() }
    }
}

thread_local! {
    static APP: Cell<Option<&'static SpaceApp>> = const { Cell::new(None) };
}

/// Call once before anything else of this crate.
pub fn configure(app: &'static SpaceApp) {
    APP.with(|a| a.set(Some(app)));
}

pub fn app() -> &'static SpaceApp {
    APP.with(Cell::get).expect("spaces_web::configure was called")
}
