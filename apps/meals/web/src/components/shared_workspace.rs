//! Everything for one household: plan, meals, settings, versions and this device.
//! Saving, versions and invitations come from `spaces-web`.

use leptos::prelude::*;
use mahlzeiten_core::links::DeviceAccess;
use mahlzeiten_core::{MealPlan, SharedRecipe, apply_recipe_updates};
use spaces_web::components::gate::Opened;
use spaces_web::components::workspace::{
    delete_section, invite_section, leave_section, name_section, sync_notices, sync_status,
};
use spaces_web::store::Store;

use super::plan_editor::{PlanEditor, download_plan_copy, today_signal};
use crate::photos::PhotoSource;
use crate::plan_ctx::PlanCtx;
use crate::public_api::{PublicRecipes, PublicState};

/// The token the store was opened with, for invitations.
fn open_token(store: &Store) -> String {
    match store {
        Store::Github { token } => token.clone(),
        Store::Browser => "dev".into(),
    }
}

#[component]
fn BackupCopy(label: String, plan: RwSignal<MealPlan>, photos: PhotoSource) -> impl IntoView {
    let photos = StoredValue::new_local(photos);
    let download = move |_| download_plan_copy(label.clone(), plan.get_untracked(), photos.get_value());
    view! {
        <div>
            <h2>"Sicherungskopie"</h2>
            <p class="muted">"Lädt den aktuellen Plan als unverschlüsselte JSON-Datei herunter. Sie lässt sich auf der Startseite unter «Datei auf diesem Gerät» öffnen."</p>
            <button type="button" class="button" on:click=download>"Kopie herunterladen"</button>
        </div>
    }
}

#[component]
pub fn SharedWorkspace(
    opened: Opened<MealPlan>,
    #[prop(into)] on_leave: Callback<()>,
    #[prop(into)] on_home: Callback<()>,
) -> impl IntoView {
    let editor = opened.editor();
    let Opened { store, space: household, .. } = opened;
    let access = DeviceAccess { space_id: household.id.clone(), token: open_token(&store) };
    let today = today_signal();
    let ctx = PlanCtx::new(editor.draft, editor.validation, today, Some(Callback::new(move |()| editor.step_done())));
    let photos = PhotoSource::Shared { store: store.clone(), household: household.clone() };
    let api = PublicRecipes::new(store, household, photos.clone(), ctx, editor.name);
    provide_context(api);

    // Imported recipes follow the newest version their household published.
    Effect::new(move |_| {
        let recipes: Vec<SharedRecipe> = match &*api.state.read() {
            PublicState::Ready { entries, .. } => entries.iter().map(|e| e.listed.public.recipe.clone()).collect(),
            _ => return,
        };
        let mut plan = editor.draft.get();
        if apply_recipe_updates(&mut plan, &recipes) {
            editor.draft.set(plan);
            editor.step_done();
        }
    });

    let more_photos = StoredValue::new_local(photos.clone());
    let title = Signal::derive(move || editor.name.get());
    view! {
        <PlanEditor title mode_label="Online" switcher=true ctx photos
            invalid_note="Gespeichert wird erst, wenn alle Eingaben gültig sind:" on_close=on_home
            bar=move || sync_notices(editor) status=move || sync_status(editor)
            more=move || view! {
                <section class="card stack">
                    {invite_section(access.clone(), editor.name.get_untracked())}
                    {name_section(editor)}
                    <BackupCopy label=editor.name.get_untracked() plan=editor.draft photos=more_photos.get_value() />
                    {leave_section(editor.name.get_untracked(), on_leave)}
                    {delete_section(editor, on_leave)}
                </section>
            } />
    }
}
