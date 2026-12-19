//! Everything for one online recipe book: recipes, sharing and this device.
//! Saving, versions and invitations come from `spaces-web`.

use backen_core::links::DeviceAccess;
use backen_core::{RecipeBook, SharedRecipe, apply_recipe_updates};
use leptos::prelude::*;
use spaces_web::components::gate::Opened;
use spaces_web::components::workspace::{
    access_section, delete_section, invite_section, leave_section, members_section, name_section, sync_notices, sync_status,
};

use super::editor::{BookEditor, download_book_copy, today_signal};
use crate::book_ctx::BookCtx;
use crate::photos::PhotoSource;
use crate::public_api::{PublicRecipes, PublicState};

#[component]
fn BackupCopy(label: String, book: RwSignal<RecipeBook>, photos: PhotoSource) -> impl IntoView {
    let photos = StoredValue::new_local(photos);
    let download = move |_| download_book_copy(label.clone(), book.get_untracked(), photos.get_value());
    view! {
        <div>
            <h2>"Sicherungskopie"</h2>
            <p class="muted">"Lädt alle Rezepte als unverschlüsselte JSON-Datei herunter. Sie lässt sich auf der Startseite unter «Datei auf diesem Gerät» öffnen."</p>
            <button type="button" class="button" on:click=download>"Kopie herunterladen"</button>
        </div>
    }
}

#[component]
pub fn SharedWorkspace(
    opened: Opened<RecipeBook>,
    #[prop(into)] on_leave: Callback<()>,
    #[prop(into)] on_home: Callback<()>,
) -> impl IntoView {
    let editor = opened.editor();
    let Opened { store, space, .. } = opened;
    let access = DeviceAccess { space_id: space.id.clone(), token: store.token() };
    let today = today_signal();
    let ctx = BookCtx::new(editor.draft, editor.validation, today, Some(Callback::new(move |()| editor.step_done())));
    let photos = PhotoSource::Shared { store: store.clone(), space: space.clone() };
    let api = PublicRecipes::new(store, space, photos.clone(), ctx, editor.name);
    provide_context(api);

    // Taken-over recipes follow the newest version their book published.
    Effect::new(move |_| {
        let published: Vec<SharedRecipe> = match &*api.state.read() {
            PublicState::Ready { entries, .. } => entries.iter().map(|e| e.listed.public.recipe.clone()).collect(),
            _ => return,
        };
        let mut book = editor.draft.get();
        if apply_recipe_updates(&mut book, &published) {
            editor.draft.set(book);
            editor.step_done();
        }
    });

    let more_photos = StoredValue::new_local(photos.clone());
    let title = Signal::derive(move || editor.name.get());
    view! {
        <BookEditor title mode_label="Online" switcher=true ctx photos
            invalid_note="Gespeichert wird erst, wenn alle Eingaben gültig sind:" on_close=on_home
            bar=move || sync_notices(editor) status=move || sync_status(editor)
            more=move || view! {
                <section class="card stack">
                    {invite_section(access.clone(), editor.name.get_untracked())}
                    {members_section(editor)}
                    {access_section()}
                    {name_section(editor)}
                    <BackupCopy label=editor.name.get_untracked() book=editor.draft photos=more_photos.get_value() />
                    {leave_section(editor.name.get_untracked(), on_leave)}
                    {delete_section(editor, on_leave)}
                </section>
            } />
    }
}
