//! The language of the texts: German or English, side by side where they are used.
//!
//! `tr("Zurück", "Back")` is the text in the current language, `trf!("{n} frei", "{n} left")`
//! the same for `format!`. The language is set once at start and stays while the page is
//! open. Dates, numbers and amounts are written the Swiss way in both.
//! What is stored or read by machines, like the messages of the commits, is not translated.

use std::sync::atomic::{AtomicBool, Ordering};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Lang {
    #[default]
    German,
    English,
}

static ENGLISH: AtomicBool = AtomicBool::new(false);

impl Lang {
    pub const ALL: [Self; 2] = [Self::German, Self::English];

    /// As kept on the device and written in `<html lang>`.
    pub fn code(self) -> &'static str {
        match self {
            Self::German => "de",
            Self::English => "en",
        }
    }

    /// Its own name for itself.
    pub fn name(self) -> &'static str {
        match self {
            Self::German => "Deutsch",
            Self::English => "English",
        }
    }

    pub fn from_code(code: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|l| l.code() == code)
    }

    /// For someone who has not chosen: German if the browser asks for it, otherwise English.
    pub fn of_browser(language: &str) -> Self {
        if language.to_ascii_lowercase().starts_with("de") { Self::German } else { Self::English }
    }
}

/// Once at start, before any text is made.
pub fn set_lang(lang: Lang) {
    ENGLISH.store(lang == Lang::English, Ordering::Relaxed);
}

pub fn lang() -> Lang {
    if ENGLISH.load(Ordering::Relaxed) { Lang::English } else { Lang::German }
}

/// The text in the current language.
pub fn tr<T>(german: T, english: T) -> T {
    match lang() {
        Lang::German => german,
        Lang::English => english,
    }
}

/// `format!` in the current language: the German text, the English one, then the arguments of both.
#[macro_export]
macro_rules! trf {
    ($german:literal, $english:literal $(, $($args:tt)*)?) => {
        match $crate::lang::lang() {
            $crate::lang::Lang::German => ::std::format!($german $(, $($args)*)?),
            $crate::lang::Lang::English => ::std::format!($english $(, $($args)*)?),
        }
    };
}
