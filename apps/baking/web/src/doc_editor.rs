//! The local mode: one recipe book in a file (see [`spaces_web::local_file`]).

use backen_core::RecipeBook;
use backen_core::storage::Error;
use backen_core::storage::document::{self as file, BookDocument, Revision};
use leptos::task::spawn_local;
use recipe_web::photos::{cache_photos, cached_photos};
use spaces_web::local_file::{self, LocalFile};

use crate::working_copy::store_working_copy;

pub enum BookFile {}

pub type DocEditor = local_file::DocEditor<BookFile>;
pub type Session = local_file::Session<BookDocument, RecipeBook>;
pub type SaveProblem = local_file::SaveProblem<BookDocument>;

impl LocalFile for BookFile {
    type Document = BookDocument;
    type Revision = Revision;
    type Content = RecipeBook;

    fn name(document: &BookDocument) -> &str {
        &document.name
    }

    fn latest(document: &BookDocument) -> &Revision {
        file::latest_revision(document)
    }

    fn content(revision: &Revision) -> &RecipeBook {
        &revision.book
    }

    fn append(document: &BookDocument, book: &RecipeBook, note: &str, now: &str) -> Result<BookDocument, Error> {
        file::append_revision(document, book, note, now)
    }

    fn restore(document: &BookDocument, version: u64, now: &str) -> Result<BookDocument, Error> {
        file::restore_revision(document, version, now)
    }

    fn parse(text: &str) -> Result<BookDocument, Error> {
        file::parse_document(text)
    }

    fn is_changed_elsewhere(last_known: &BookDocument, on_disk: &BookDocument) -> bool {
        file::is_changed_elsewhere(last_known, on_disk)
    }

    fn file_name_for(name: &str) -> String {
        file::file_name_for(name)
    }

    async fn file_content(document: &BookDocument) -> String {
        // With the photos its versions refer to, taken from this device.
        let ids = file::referenced_photo_ids(document);
        let mut photos = document.photos.clone().unwrap_or_default();
        photos.retain(|id, _| ids.contains(id));
        photos.extend(cached_photos(&ids).await);
        file::serialize_document(document, Some(&photos))
    }

    fn keep(document: &BookDocument, draft: &RecipeBook, file_name: &str, saved_to_file: bool) {
        store_working_copy(document, draft, file_name, saved_to_file);
    }

    fn reloaded(document: &BookDocument) {
        let photos = document.photos.clone();
        spawn_local(async move { cache_photos(photos.as_ref()).await });
    }
}
