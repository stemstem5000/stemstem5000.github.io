//! The spaces a device knows: one entry per space with its token and label,
//! and which one is open. Kept as JSON in the browser's local storage.
//!
//! Earlier versions knew a single space, stored as `{householdId, token}`;
//! [`SpaceList::load`] takes it over, so a device stays logged in.

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::links::DeviceAccess;
use crate::validation::is_hex_id;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct KnownSpace {
    pub id: String,
    pub token: String,
    /// The space's name from the signed registry; empty until the space was opened once.
    #[serde(default)]
    pub label: String,
}

impl KnownSpace {
    pub fn access(&self) -> DeviceAccess {
        DeviceAccess { space_id: self.id.clone(), token: self.token.clone() }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct SpaceList {
    pub spaces: Vec<KnownSpace>,
    /// The open space; always one of `spaces`, or None if there are none.
    pub active: Option<String>,
}

/// The single access of earlier versions.
fn legacy_access(text: &str) -> Option<KnownSpace> {
    let raw: Value = serde_json::from_str(text).ok()?;
    let id = raw["householdId"].as_str().filter(|id| is_hex_id(id))?;
    let token = raw["token"].as_str().filter(|t| !t.is_empty())?;
    Some(KnownSpace { id: id.to_owned(), token: token.to_owned(), label: String::new() })
}

impl SpaceList {
    /// Reads the stored list; without one, takes over the single access of
    /// earlier versions. Anything unreadable counts as no list.
    pub fn load(list: Option<&str>, legacy: Option<&str>) -> Self {
        if let Some(list) = list.and_then(|text| serde_json::from_str::<SpaceList>(text).ok()) {
            return list.normalized();
        }
        match legacy.and_then(legacy_access) {
            Some(space) => SpaceList { active: Some(space.id.clone()), spaces: vec![space] },
            None => SpaceList::default(),
        }
    }

    pub fn to_json(&self) -> String {
        serde_json::to_string(self).expect("lists serialize")
    }

    /// Drops broken and repeated entries and makes `active` point to an existing one.
    fn normalized(mut self) -> Self {
        let mut seen = Vec::new();
        self.spaces.retain(|s| {
            let keep = is_hex_id(&s.id) && !s.token.is_empty() && !seen.contains(&s.id);
            seen.push(s.id.clone());
            keep
        });
        if self.active.as_ref().is_none_or(|id| !self.contains(id)) {
            self.active = self.spaces.first().map(|s| s.id.clone());
        }
        self
    }

    pub fn contains(&self, id: &str) -> bool {
        self.spaces.iter().any(|s| s.id == id)
    }

    pub fn get(&self, id: &str) -> Option<&KnownSpace> {
        self.spaces.iter().find(|s| s.id == id)
    }

    pub fn active(&self) -> Option<&KnownSpace> {
        self.active.as_deref().and_then(|id| self.get(id))
    }

    /// Adds a space from an invitation and opens it. A known space keeps its
    /// place and label and only gets the new token.
    pub fn add(&mut self, access: &DeviceAccess) {
        match self.spaces.iter_mut().find(|s| s.id == access.space_id) {
            Some(known) => known.token = access.token.clone(),
            None => self.spaces.push(KnownSpace {
                id: access.space_id.clone(),
                token: access.token.clone(),
                label: String::new(),
            }),
        }
        self.active = Some(access.space_id.clone());
    }

    /// Opens a known space; false if there is none with this id.
    pub fn activate(&mut self, id: &str) -> bool {
        let known = self.contains(id);
        if known {
            self.active = Some(id.to_owned());
        }
        known
    }

    /// Removes a space from this device. If it was open, the first remaining one is opened.
    pub fn remove(&mut self, id: &str) {
        self.spaces.retain(|s| s.id != id);
        if self.active.as_deref() == Some(id) {
            self.active = self.spaces.first().map(|s| s.id.clone());
        }
    }

    /// The person's current token replaces every older one. True if there was one.
    pub fn use_token(&mut self, token: &str) -> bool {
        let mut changed = false;
        for space in self.spaces.iter_mut().filter(|s| s.token != token) {
            space.token = token.to_owned();
            changed = true;
        }
        changed
    }

    /// Remembers the name from the registry. True if it changed.
    pub fn set_label(&mut self, id: &str, label: &str) -> bool {
        match self.spaces.iter_mut().find(|s| s.id == id) {
            Some(known) if known.label != label => {
                known.label = label.to_owned();
                true
            }
            _ => false,
        }
    }
}
