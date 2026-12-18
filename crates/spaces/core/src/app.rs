//! What differs between the apps: names, storage keys and the data repository.
//! Plain data, so each app's core can define its own and the
//! home screen can list the spaces of every app.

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
    /// Accusative, for «… anlegen»: «einen neuen Haushalt», «ein neues Budget»
    pub a_new_space: &'static str,
    /// Dative: «einem Haushalt», «einem Budget»
    pub a_space: &'static str,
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
    pub words: Words,
}

impl SpaceApp {
    pub fn key(&self, name: &str) -> String {
        format!("{}:{name}", self.storage_prefix)
    }
}
