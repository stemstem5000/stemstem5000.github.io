//! Names shown to the user and the intervals behind the frequencies.

use crate::model::{Effort, EntryKind, Frequency};
use spaces_core::lang::tr;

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
            Frequency::Often => tr("Oft (~wöchentlich)", "Often (~weekly)"),
            Frequency::Regular => tr("Regelmässig (~2–3 Wochen)", "Regularly (~2–3 weeks)"),
            Frequency::Occasional => tr("Gelegentlich (~monatlich)", "Occasionally (~monthly)"),
            Frequency::Rare => tr("Selten (~alle 2–3 Monate)", "Rarely (~every 2–3 months)"),
        }
    }

    pub fn short(self) -> &'static str {
        match self {
            Frequency::Often => tr("~wöchentlich", "~weekly"),
            Frequency::Regular => tr("~alle 2–3 Wochen", "~every 2–3 weeks"),
            Frequency::Occasional => tr("~monatlich", "~monthly"),
            Frequency::Rare => tr("~alle 2–3 Monate", "~every 2–3 months"),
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
            Effort::Quick => tr("Schnell", "Quick"),
            Effort::Normal => tr("Normal", "Normal"),
            Effort::Elaborate => tr("Aufwändig", "Elaborate"),
        }
    }

    pub fn short(self) -> &'static str {
        match self {
            Effort::Quick => tr("schnell", "quick"),
            Effort::Normal => "normal",
            Effort::Elaborate => tr("aufwändig", "elaborate"),
        }
    }

    /// Label for the most effort allowed in a slot.
    pub fn max_label(self) -> &'static str {
        match self {
            Effort::Quick => tr("nur schnell", "only quick"),
            Effort::Normal => tr("bis normal", "up to normal"),
            Effort::Elaborate => tr("auch aufwändig", "also elaborate"),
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
            EntryKind::Meal => tr("Gericht", "Dish"),
            EntryKind::Out => tr("Auswärts / nichts", "Eating out / nothing"),
            EntryKind::Leftovers => tr("Reste", "Leftovers"),
        }
    }
}

/// Monday first.
pub fn weekday_names() -> [&'static str; 7] {
    tr(
        ["Montag", "Dienstag", "Mittwoch", "Donnerstag", "Freitag", "Samstag", "Sonntag"],
        ["Monday", "Tuesday", "Wednesday", "Thursday", "Friday", "Saturday", "Sunday"],
    )
}

pub fn weekday_short(index: usize) -> &'static str {
    tr(["Mo", "Di", "Mi", "Do", "Fr", "Sa", "So"], ["Mon", "Tue", "Wed", "Thu", "Fri", "Sat", "Sun"])[index]
}
