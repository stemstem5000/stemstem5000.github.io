//! Where plans are kept: a local file with versions, or the shared data
//! repository (encrypted households, signed registry, published recipes).
//!
//! Encryption and the repository are reached through the traits [`Crypto`] and
//! [`DataStore`]: the browser implements them with WebCrypto and the GitHub
//! API, the tests with pure Rust and memory.

pub mod crypto;
pub mod encoding;
pub mod household;
pub mod photos;
pub mod plan_document;
pub mod public_recipes;
pub mod registry;
pub mod store;

use std::fmt;

pub use crypto::{Crypto, KdfParams};
pub use store::{DataStore, DirEntry, MemoryStore, RemoteFile};

use crate::validation::ValidationIssue;

/// Everything that can go wrong while loading or saving; the messages are shown to the user.
#[derive(Clone, Debug, PartialEq)]
pub enum Error {
    /// The file was changed elsewhere since it was read.
    Conflict,
    /// The token is missing, expired or has no access to the repository.
    Access,
    /// GitHub could not be reached or answered with an error.
    Remote(String),
    /// The passphrase is wrong or the ciphertext was altered.
    Decryption,
    InvalidHouseholdFile(Vec<ValidationIssue>),
    /// The file is older than a version this device has already seen.
    Rollback {
        found: u64,
        expected: u64,
    },
    /// The household's file was deleted from the repository.
    MissingHousehold,
    InvalidRegistry(String),
    InvalidPhoto(String),
    InvalidRecipe,
    /// Another key than this household's own is the one that counts for it.
    KeyTaken,
    InvalidDocument(Vec<ValidationIssue>),
    /// Anything else, with a message for the user.
    Other(String),
}

fn issues_text(issues: &[ValidationIssue]) -> String {
    issues
        .iter()
        .map(|i| format!("{}: {}", if i.path.is_empty() { "(Datei)" } else { &i.path }, i.message))
        .collect::<Vec<_>>()
        .join("; ")
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Error::Conflict => write!(f, "Die Datei wurde inzwischen anderswo geändert"),
            Error::Access => write!(
                f,
                "Kein Zugriff auf die Daten: Der Zugangsschlüssel (Token) ist ungültig oder abgelaufen. \
                 Bitte um einen neuen Einladungslink."
            ),
            Error::Remote(message) | Error::InvalidRegistry(message) | Error::InvalidPhoto(message) => {
                write!(f, "{message}")
            }
            Error::Other(message) => write!(f, "{message}"),
            Error::Decryption => write!(f, "Entschlüsseln fehlgeschlagen: Passphrase falsch oder Daten verändert"),
            Error::InvalidHouseholdFile(issues) => write!(f, "Ungültige Haushaltsdatei: {}", issues_text(issues)),
            Error::Rollback { .. } => write!(
                f,
                "Im Repository liegt eine ältere Version eures Plans als die, die dieses Gerät schon kannte – jemand \
                 hat sie zurückgesetzt. Lade die Seite neu, um die neuste gültige Version wiederherzustellen."
            ),
            Error::MissingHousehold => write!(
                f,
                "Die Datei eures Haushalts wurde aus dem Repository gelöscht. Lade die Seite neu, um sie aus dem \
                 Verlauf wiederherzustellen."
            ),
            Error::InvalidRecipe => {
                write!(f, "Das veröffentlichte Rezept ist beschädigt oder nicht vom angegebenen Haushalt signiert.")
            }
            Error::KeyTaken => write!(
                f,
                "Für euren Haushalt ist schon ein anderer Signaturschlüssel eingetragen. Deshalb könnt ihr nichts \
                 veröffentlichen. Wende dich an den Admin."
            ),
            Error::InvalidDocument(issues) => write!(f, "Ungültige Datei: {}", issues_text(issues)),
        }
    }
}

impl std::error::Error for Error {}
