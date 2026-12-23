//! Everything for one online list: the list, sharing and this device.
//! Saving, versions and invitations come from `spaces-web`.

use std::time::Duration;

use einkaufen_core::ShoppingList;
use leptos::prelude::*;
use mahlzeiten_core::MealPlan;
use spaces_web::components::gate::Opened;
use spaces_web::components::invitations::invite_card;
use spaces_web::components::workspace::{fold, more_tab, sync_notices, sync_status};
use spaces_web::editor::Notice;

use super::editor::{ListEditor, download_list_copy};
use crate::browser::is_visible;
use crate::list_ctx::ListCtx;

/// Two people in the shop want to see soon what the other has: looks for
/// changes more often than the other apps. Only while the app is in front.
const POLL_INTERVAL: Duration = Duration::from_secs(10);

#[component]
fn BackupCopy(#[prop(into)] name: Signal<String>, list: RwSignal<ShoppingList>) -> impl IntoView {
    let download = move |_| list.with_untracked(|list| download_list_copy(&name.get_untracked(), list));
    fold(
        "Sicherungskopie",
        "als Datei herunterladen".to_owned(),
        view! {
            <div>
                <p class="muted">"Lädt die Liste als unverschlüsselte JSON-Datei herunter. Sie lässt sich öffnen, wenn die App in den Einstellungen auf «Lokal» steht."</p>
                <button type="button" class="button" on:click=download>"Kopie herunterladen"</button>
            </div>
        },
    )
}

#[component]
pub fn SharedWorkspace(
    opened: Opened<ShoppingList>,
    #[prop(into)] on_leave: Callback<()>,
    #[prop(into)] on_home: Callback<()>,
) -> impl IntoView {
    let editor = opened.editor();
    let id = editor.space.with_value(|s| s.id.clone());
    let ctx = ListCtx::new(editor.draft, editor.validation, Some(Callback::new(move |()| editor.step_done())), &id);

    let look = move || {
        if is_visible() {
            editor.refresh();
        }
    };
    if let Ok(handle) = set_interval_with_handle(look, POLL_INTERVAL) {
        on_cleanup(move || handle.clear());
    }
    // In the shop the other person changes something all the time. A message
    // each time would push the list down just when somebody taps on it.
    Effect::new(move |_| {
        if matches!(editor.notice.get(), Some(Notice::ChangedElsewhere | Notice::Merged)) {
            editor.notice.set(None);
        }
    });

    let title = Signal::derive(move || editor.name.get());
    view! {
        <ListEditor title mode_label="Online" switcher=true ctx
            invalid_note="Gespeichert wird erst, wenn alle Eingaben gültig sind:" on_close=on_home
            bar=move || view! {
                {sync_notices(editor)}
                {invite_card::<_, MealPlan>(editor, &mahlzeiten_core::SPACE_APP, "Wer kauft mit ein?", "Kochen")}
            } status=move || sync_status(editor)
            more=move || view! {
                {more_tab(editor, on_leave, view! { <BackupCopy name=editor.name list=editor.draft /> })}
            } />
    }
}
