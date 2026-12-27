use crate::lang::tr;
use crate::trf;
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
            Error::Conflict => write!(
                f,
                "{}",
                tr("Die Datei wurde inzwischen anderswo geändert", "The file was changed elsewhere in the meantime")
            ),
            Error::Access => write!(
                f,
                "{}",
                trf!(
                    "Kein Zugriff auf die Daten: Der Zugangsschlüssel (Token) ist ungültig oder abgelaufen. \
                 Bitte den Admin um einen neuen Zugangslink.",
                    "No access to the data: the access key (token) is invalid or has expired. Ask the admin for a new access link."
                )
            ),
            Error::Remote(message) | Error::InvalidContent(message) | Error::Other(message) => write!(f, "{message}"),
            Error::Offline => write!(f, "{}", tr("Keine Verbindung zu GitHub", "No connection to GitHub")),
            Error::LastMember => write!(
                f,
                "{}",
                tr(
                    "Ausser dir ist niemand mehr dabei: Verlassen geht nicht, nur löschen.",
                    "Nobody else is a member any more: you cannot leave, only delete."
                )
            ),
            Error::Decryption => write!(
                f,
                "{}",
                tr(
                    "Entschlüsseln fehlgeschlagen: Passphrase falsch oder Daten verändert",
                    "Decryption failed: wrong passphrase or changed data"
                )
            ),
            Error::InvalidSpaceFile(issues) => write!(
                f,
                "{}",
                trf!("Ungültige Datei im Repository: {}", "Invalid file in the repository: {}", issues_text(issues))
            ),
            Error::Rollback { .. } => write!(
                f,
                "{}",
                trf!(
                    "Im Repository liegt eine ältere Version als die, die dieses Gerät schon kannte – jemand hat sie \
                 zurückgesetzt. Lade die Seite neu, um die neuste gültige Version wiederherzustellen.",
                    "The repository holds an older version than the one this device already knew – someone has reset it. Reload the page to restore the newest valid version."
                )
            ),
            Error::MissingSpace => write!(
                f,
                "{}",
                trf!(
                    "Die Datei wurde aus dem Repository gelöscht. Lade die Seite neu, um sie aus dem Verlauf \
                 wiederherzustellen.",
                    "The file was deleted from the repository. Reload the page to restore it from the history."
                )
            ),
            Error::Deleted => write!(
                f,
                "{}",
                tr(
                    "Gelöscht: Jemand hat das für alle gelöscht. Lade die Seite neu.",
                    "Deleted: someone deleted this for everyone. Reload the page."
                )
            ),
            Error::InvalidDocument(issues) => {
                write!(f, "{}", trf!("Ungültige Datei: {}", "Invalid file: {}", issues_text(issues)))
            }
        }
    }
}

impl std::error::Error for Error {}

/// Whether GitHub refuses a request only for now, because there were too many: it answers
/// that with 403, like for a token without access, and only the details tell them apart.
/// `remaining` and `retry_after` are the headers `x-ratelimit-remaining` and `retry-after`.
pub fn is_rate_limit(status: u16, remaining: Option<&str>, retry_after: Option<&str>, message: &str) -> bool {
    let limited = || remaining == Some("0") || retry_after.is_some() || message.to_lowercase().contains("rate limit");
    status == 429 || (status == 403 && limited())
}

#[cfg(test)]
mod tests {
    use super::is_rate_limit;

    #[test]
    fn too_many_requests_are_not_a_lost_access() {
        assert!(is_rate_limit(403, Some("0"), None, ""));
        assert!(is_rate_limit(403, None, Some("60"), ""));
        assert!(is_rate_limit(403, Some("4000"), None, "You have exceeded a secondary rate limit."));
        assert!(is_rate_limit(429, None, None, ""));
        assert!(!is_rate_limit(403, Some("4999"), None, "Resource not accessible by personal access token"));
        assert!(!is_rate_limit(401, Some("0"), None, "Bad credentials"));
    }
}
