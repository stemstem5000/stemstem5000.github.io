//! What every app's validation shares.
use crate::lang::tr;

/// One problem with a value, at a dotted path such as `meals.3.name`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ValidationIssue {
    /// Dotted path to the field; empty for the whole file.
    pub path: String,
    pub message: String,
}

impl ValidationIssue {
    pub fn new(path: impl Into<String>, message: impl Into<String>) -> Self {
        Self { path: path.into(), message: message.into() }
    }
}

/// Length as JavaScript counts it (UTF-16 code units), like the limits of the input fields.
pub fn js_length(text: &str) -> usize {
    text.encode_utf16().count()
}

/// 16 lower-case hex digits: ids of spaces, photos and published recipes.
pub fn is_hex_id(value: &str) -> bool {
    value.len() == 16 && value.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'))
}

pub(crate) fn issues_text(issues: &[ValidationIssue]) -> String {
    issues
        .iter()
        .map(|i| format!("{}: {}", if i.path.is_empty() { tr("(Datei)", "(file)") } else { &i.path }, i.message))
        .collect::<Vec<_>>()
        .join("; ")
}
