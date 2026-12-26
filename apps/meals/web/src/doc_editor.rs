//! The local mode: one plan document in a file (see [`spaces_web::local_file`]).

use leptos::task::spawn_local;
use mahlzeiten_core::MealPlan;
use mahlzeiten_core::storage::Error;
use mahlzeiten_core::storage::plan_document::{self as file, PlanDocument, Revision};
use recipe_web::photos::{cache_photos, cached_photos};
use spaces_web::local_file::{self, LocalFile};

use crate::working_copy::store_working_copy;

pub enum PlanFile {}

pub type DocEditor = local_file::DocEditor<PlanFile>;
pub type Session = local_file::Session<PlanDocument, MealPlan>;
pub type SaveProblem = local_file::SaveProblem<PlanDocument>;

impl LocalFile for PlanFile {
    type Document = PlanDocument;
    type Revision = Revision;
    type Content = MealPlan;

    fn name(document: &PlanDocument) -> &str {
        &document.name
    }

    fn latest(document: &PlanDocument) -> &Revision {
        file::latest_revision(document)
    }

    fn content(revision: &Revision) -> &MealPlan {
        &revision.plan
    }

    fn append(document: &PlanDocument, plan: &MealPlan, note: &str, now: &str) -> Result<PlanDocument, Error> {
        file::append_revision(document, plan, note, now)
    }

    fn restore(document: &PlanDocument, version: u64, now: &str) -> Result<PlanDocument, Error> {
        file::restore_revision(document, version, now)
    }

    fn parse(text: &str) -> Result<PlanDocument, Error> {
        file::parse_document(text)
    }

    fn is_changed_elsewhere(last_known: &PlanDocument, on_disk: &PlanDocument) -> bool {
        file::is_changed_elsewhere(last_known, on_disk)
    }

    fn file_name_for(name: &str) -> String {
        file::file_name_for(name)
    }

    async fn file_content(document: &PlanDocument) -> String {
        // With the photos its versions refer to, taken from this device.
        let ids = file::referenced_photo_ids(document, &[]);
        let mut photos = document.photos.clone().unwrap_or_default();
        photos.retain(|id, _| ids.contains(id));
        photos.extend(cached_photos(&ids).await);
        file::serialize_document(document, Some(&photos))
    }

    fn keep(document: &PlanDocument, draft: &MealPlan, file_name: &str, saved_to_file: bool) {
        store_working_copy(document, draft, file_name, saved_to_file);
    }

    fn reloaded(document: &PlanDocument) {
        let photos = document.photos.clone();
        spawn_local(async move { cache_photos(photos.as_ref()).await });
    }
}
