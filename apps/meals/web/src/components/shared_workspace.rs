//! Everything for one household: plan, meals, settings, versions and this device.
//! Saving, versions and invitations come from `spaces-web`.

use leptos::prelude::*;
use mahlzeiten_core::{MealPlan, SharedRecipe, apply_recipe_updates};
use spaces_core::lang::tr;
use spaces_web::components::gate::Opened;
use spaces_web::components::handover::provide_handover;
use spaces_web::components::workspace::{offer_space_settings, option_row, sync_notices, sync_status};

use super::plan_editor::{PlanEditor, download_plan_copy, today_signal};
use crate::plan_ctx::PlanCtx;
use crate::public_api::{PublicRecipes, PublicState};
use recipe_web::photos::PhotoSource;

#[component]
fn BackupCopy(label: String, plan: RwSignal<MealPlan>, photos: PhotoSource) -> impl IntoView {
    let photos = StoredValue::new_local(photos);
    let download = move |_| download_plan_copy(label.clone(), plan.get_untracked(), photos.get_value());
    option_row(
        tr("Sicherungskopie", "Backup copy"),
        tr(
            "Lädt den aktuellen Plan als unverschlüsselte JSON-Datei herunter. Öffnen kannst du sie auf der Startseite der App.",
            "Downloads the current plan as an unencrypted JSON file. You can open it on the start page of the app.",
        ),
        view! { <button type="button" class="button" on:click=download>{tr("Kopie herunterladen", "Download copy")}</button> },
    )
}

#[component]
pub fn SharedWorkspace(
    opened: Opened<MealPlan>,
    #[prop(into)] on_leave: Callback<()>,
    #[prop(into)] on_home: Callback<()>,
) -> impl IntoView {
    let editor = opened.editor();
    provide_handover(editor);
    let Opened { store, space: household, .. } = opened;
    let today = today_signal();
    let ctx = PlanCtx::new(editor.draft, editor.validation, today);
    let photos = PhotoSource::Shared { store: store.clone(), space: household.clone() };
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
        }
    });

    let more_photos = StoredValue::new_local(photos.clone());
    offer_space_settings(editor, on_leave, move || {
        view! {
            <BackupCopy label=editor.name.get_untracked() plan=editor.draft photos=more_photos.get_value() />
        }
        .into_any()
    });
    let title = Signal::derive(move || editor.name.get());
    view! {
        <PlanEditor title mode_label=tr("Online", "Online") switcher=true ctx photos
            invalid_note=tr("Gespeichert wird erst, wenn alle Eingaben gültig sind:", "It is only saved when all entries are valid:") on_close=on_home
            bar=move || sync_notices(editor) status=move || sync_status(editor) />
    }
}
