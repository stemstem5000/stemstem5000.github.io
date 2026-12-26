//! The local mode: one shopping list in a file (see [`spaces_web::local_file`]).

use einkaufen_core::ShoppingList;
use einkaufen_core::storage::Error;
use einkaufen_core::storage::document::{self as file, ListDocument, Revision};

use spaces_web::local_file::{self, LocalFile};

use crate::working_copy::store_working_copy;

pub enum ListFile {}

pub type DocEditor = local_file::DocEditor<ListFile>;
pub type Session = local_file::Session<ListDocument, ShoppingList>;
pub type SaveProblem = local_file::SaveProblem<ListDocument>;

impl LocalFile for ListFile {
    type Document = ListDocument;
    type Revision = Revision;
    type Content = ShoppingList;

    fn name(document: &ListDocument) -> &str {
        &document.name
    }

    fn latest(document: &ListDocument) -> &Revision {
        file::latest_revision(document)
    }

    fn content(revision: &Revision) -> &ShoppingList {
        &revision.list
    }

    fn append(document: &ListDocument, list: &ShoppingList, note: &str, now: &str) -> Result<ListDocument, Error> {
        file::append_revision(document, list, note, now)
    }

    fn restore(document: &ListDocument, version: u64, now: &str) -> Result<ListDocument, Error> {
        file::restore_revision(document, version, now)
    }

    fn parse(text: &str) -> Result<ListDocument, Error> {
        file::parse_document(text)
    }

    fn is_changed_elsewhere(last_known: &ListDocument, on_disk: &ListDocument) -> bool {
        file::is_changed_elsewhere(last_known, on_disk)
    }

    fn file_name_for(name: &str) -> String {
        file::file_name_for(name)
    }

    async fn file_content(document: &ListDocument) -> String {
        file::serialize_document(document)
    }

    fn keep(document: &ListDocument, draft: &ShoppingList, file_name: &str, saved_to_file: bool) {
        store_working_copy(document, draft, file_name, saved_to_file);
    }
}
