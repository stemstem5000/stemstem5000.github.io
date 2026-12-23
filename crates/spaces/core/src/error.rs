use std::fmt;

use crate::validation::{ValidationIssue, issues_text};

/// Everything that can go wrong while loading or saving; the messages are shown to the user.
#[derive(Clone, Debug, PartialEq)]
pub enum Error {
    /// The file was changed elsewhere since it was read.
    Conflict,
    /// The token is missing, expired or has no access to the repository.
    Access,
    /// GitHub answered with an error.
    Remote(String),
    /// GitHub could not be reached: no network, or the request did not get through.
    Offline,
    /// The passphrase is wrong or the ciphertext was altered.
    Decryption,
    InvalidSpaceFile(Vec<ValidationIssue>),
    /// The file is older than a version this device has already seen.
    Rollback {
        found: u64,
        expected: u64,
    },
    /// The space's file was deleted from the repository.
    MissingSpace,
    /// One of the space's people deleted it.
    Deleted,
    /// Nobody else is in the space: it can only be deleted, not left.
    LastMember,
    /// Content of the app (a photo, a published recipe …) is damaged or forged; the message says what.
    InvalidContent(String),
    InvalidDocument(Vec<ValidationIssue>),
    /// Anything else, with a message for the user.
    Other(String),
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Error::Conflict => write!(f, "Die Datei wurde inzwischen anderswo geändert"),
            Error::Access => write!(
                f,
                "Kein Zugriff auf die Daten: Der Zugangsschlüssel (Token) ist ungültig oder abgelaufen. \
                 Bitte den Admin um einen neuen Zugangslink."
            ),
            Error::Remote(message) | Error::InvalidContent(message) | Error::Other(message) => write!(f, "{message}"),
            Error::Offline => write!(f, "Keine Verbindung zu GitHub"),
            Error::LastMember => write!(f, "Ausser dir ist niemand mehr dabei: Verlassen geht nicht, nur löschen."),
            Error::Decryption => write!(f, "Entschlüsseln fehlgeschlagen: Passphrase falsch oder Daten verändert"),
            Error::InvalidSpaceFile(issues) => write!(f, "Ungültige Datei im Repository: {}", issues_text(issues)),
            Error::Rollback { .. } => write!(
                f,
                "Im Repository liegt eine ältere Version als die, die dieses Gerät schon kannte – jemand hat sie \
                 zurückgesetzt. Lade die Seite neu, um die neuste gültige Version wiederherzustellen."
            ),
            Error::MissingSpace => write!(
                f,
                "Die Datei wurde aus dem Repository gelöscht. Lade die Seite neu, um sie aus dem Verlauf \
                 wiederherzustellen."
            ),
            Error::Deleted => write!(f, "Gelöscht: Jemand hat das für alle gelöscht. Lade die Seite neu."),
            Error::InvalidDocument(issues) => write!(f, "Ungültige Datei: {}", issues_text(issues)),
        }
    }
}

impl std::error::Error for Error {}
