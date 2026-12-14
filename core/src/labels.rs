//! Names shown to the user and the intervals behind the frequencies.

use crate::model::{Effort, EntryKind, Frequency};

pub const FREQUENCIES: [Frequency; 4] = [Frequency::Often, Frequency::Regular, Frequency::Occasional, Frequency::Rare];
pub const EFFORTS: [Effort; 3] = [Effort::Quick, Effort::Normal, Effort::Elaborate];

impl Frequency {
    /// Target interval in days between two servings of a meal.
    pub fn days(self) -> f64 {
        match self {
            Frequency::Often => 7.0,
            Frequency::Regular => 17.0,
            Frequency::Occasional => 30.0,
            Frequency::Rare => 75.0,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Frequency::Often => "Oft (~wöchentlich)",
            Frequency::Regular => "Regelmässig (~2–3 Wochen)",
            Frequency::Occasional => "Gelegentlich (~monatlich)",
            Frequency::Rare => "Selten (~alle 2–3 Monate)",
        }
    }

    pub fn short(self) -> &'static str {
        match self {
            Frequency::Often => "~wöchentlich",
            Frequency::Regular => "~alle 2–3 Wochen",
            Frequency::Occasional => "~monatlich",
            Frequency::Rare => "~alle 2–3 Monate",
        }
    }

    pub fn key(self) -> &'static str {
        match self {
            Frequency::Often => "often",
            Frequency::Regular => "regular",
            Frequency::Occasional => "occasional",
            Frequency::Rare => "rare",
        }
    }

    pub fn from_key(key: &str) -> Option<Self> {
        FREQUENCIES.into_iter().find(|f| f.key() == key)
    }
}

impl Effort {
    pub fn rank(self) -> usize {
        self as usize
    }

    pub fn label(self) -> &'static str {
        match self {
            Effort::Quick => "Schnell",
            Effort::Normal => "Normal",
            Effort::Elaborate => "Aufwändig",
        }
    }

    pub fn short(self) -> &'static str {
        match self {
            Effort::Quick => "schnell",
            Effort::Normal => "normal",
            Effort::Elaborate => "aufwändig",
        }
    }

    /// Label for the most effort allowed in a slot.
    pub fn max_label(self) -> &'static str {
        match self {
            Effort::Quick => "nur schnell",
            Effort::Normal => "bis normal",
            Effort::Elaborate => "auch aufwändig",
        }
    }

    pub fn key(self) -> &'static str {
        match self {
            Effort::Quick => "quick",
            Effort::Normal => "normal",
            Effort::Elaborate => "elaborate",
        }
    }

    pub fn from_key(key: &str) -> Option<Self> {
        EFFORTS.into_iter().find(|e| e.key() == key)
    }
}

impl EntryKind {
    /// Label of what is not a meal.
    pub fn label(self) -> &'static str {
        match self {
            EntryKind::Meal => "Gericht",
            EntryKind::Out => "Auswärts / nichts",
            EntryKind::Leftovers => "Reste",
        }
    }
}

pub const WEEKDAY_NAMES: [&str; 7] = ["Montag", "Dienstag", "Mittwoch", "Donnerstag", "Freitag", "Samstag", "Sonntag"];
pub const WEEKDAY_SHORT: [&str; 7] = ["Mo", "Di", "Mi", "Do", "Fr", "Sa", "So"];
