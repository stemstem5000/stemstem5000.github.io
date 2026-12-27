//! What differs between the apps: names, storage keys and the data repository.
//! Plain data, so each app's core can define its own and the
//! home screen can list the spaces of every app.

use crate::lang::{Lang, lang, tr};

/// The GitHub account that runs these apps: it owns the data repository, and the
/// account of this name in the apps is the admin. The one thing to change in a
/// copy of this repository (docs/self-hosting.md).
pub const OWNER: &str = "stemstem5000";
/// The private repository with everyone's encrypted data, see also [`crate::account::LOGIN_PATH`].
pub const DATA_REPO: &str = "app-data";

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
    /// A name for a new space, as an example: «Anna und Ben», «Budget 2027»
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
    /// Shown in headers and share sheets, e.g. «Kochen».
    pub title: &'static str,
    /// Prefix of every key in local storage and name of the IndexedDB database, e.g. `meal-plan-app`.
    pub storage_prefix: &'static str,
    pub repo_owner: &'static str,
    /// One data repository for all apps; each keeps its files in its own folder (e.g. `meals`).
    pub repo_name: &'static str,
    /// The app's folder in the data repository, without slashes.
    pub data_dir: &'static str,
    /// Whether someone signed in may still choose to work with a file on the device: only where
    /// the data is sensitive. Without an account every app works locally.
    pub local_choice: bool,
    pub words: Words,
    /// The same in English. Without it the app stays German.
    pub english: Option<English>,
}

/// The names of an app in English.
#[derive(Clone, Copy, Debug)]
pub struct English {
    pub title: &'static str,
    /// The forms are the same as in German: «of the budget», «This budget», «a new budget».
    pub words: Words,
}

impl SpaceApp {
    fn in_english(&self) -> Option<&English> {
        self.english.as_ref().filter(|_| lang() == Lang::English)
    }

    /// Its name in the current language, as in the menu; also for an app that is not
    /// translated itself, when another one names it.
    pub fn title(&self) -> &'static str {
        match self.in_english() {
            Some(english) => english.title,
            None => ALL_APPS.iter().find(|a| a.title == self.title).map_or(self.title, |a| a.title()),
        }
    }

    pub fn words(&self) -> Words {
        self.in_english().map_or(self.words, |e| e.words)
    }
}

/// Where an app is on the site, for the menu that leads from one to another.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct AppLink {
    pub title: &'static str,
    pub english: &'static str,
    /// Its path and its [`SpaceApp::data_dir`], without slashes.
    pub dir: &'static str,
}

/// All apps, in the order of the home screen (a test in `hub-core` compares them).
pub const ALL_APPS: [AppLink; 5] = [
    AppLink { title: "Budget", english: "Budget", dir: "budget" },
    AppLink { title: "Finanzen", english: "Finances", dir: "finance" },
    AppLink { title: "Kochen", english: "Cooking", dir: "meals" },
    AppLink { title: "Backen", english: "Baking", dir: "baking" },
    AppLink { title: "Einkaufen", english: "Shopping", dir: "shopping" },
];

impl AppLink {
    pub fn title(&self) -> &'static str {
        tr(self.title, self.english)
    }

    pub fn href(&self) -> String {
        format!("/{}/", self.dir)
    }

    pub fn icon(&self) -> String {
        format!("/{}/icon-192.png", self.dir)
    }
}

/// How an app works on a device: chosen per app, online unless chosen otherwise.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum AppMode {
    /// Encrypted in the data repository, with an account.
    #[default]
    Online,
    /// With a file on the device, without an account.
    Local,
}

impl AppMode {
    pub fn as_setting(self) -> &'static str {
        match self {
            AppMode::Online => "online",
            AppMode::Local => "local",
        }
    }

    /// Online for anything but a stored «local».
    pub fn from_setting(stored: Option<&str>) -> Self {
        if stored == Some("local") { AppMode::Local } else { AppMode::Online }
    }
}

impl SpaceApp {
    pub fn key(&self, name: &str) -> String {
        format!("{}:{name}", self.storage_prefix)
    }
}

#[cfg(test)]
mod tests {
    use super::AppMode;

    #[test]
    fn apps_work_online_unless_set_to_local() {
        for mode in [AppMode::Online, AppMode::Local] {
            assert_eq!(AppMode::from_setting(Some(mode.as_setting())), mode);
        }
        assert_eq!(AppMode::from_setting(None), AppMode::Online);
        assert_eq!(AppMode::from_setting(Some("?")), AppMode::Online);
    }
}
