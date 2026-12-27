//! Everything for one online list: the list, sharing and this device.
//! Saving, versions and invitations come from `spaces-web`.

use spaces_core::lang::tr;
use std::time::Duration;

use einkaufen_core::ShoppingList;
use leptos::prelude::*;
use mahlzeiten_core::MealPlan;
use spaces_web::components::gate::Opened;
use spaces_web::components::invitations::invite_card;
use spaces_web::components::workspace::{offer_space_settings, option_row, sync_notices, sync_status};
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
    option_row(
        tr("Sicherungskopie", "Backup copy"),
        tr(
            "Lädt die Liste als unverschlüsselte JSON-Datei herunter. Öffnen kannst du sie auf der Startseite der App.",
            "Downloads the list as an unencrypted JSON file. You can open it on the start page of the app.",
        ),
        view! { <button type="button" class="button" on:click=download>{tr("Kopie herunterladen", "Download copy")}</button> },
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
    let ctx = ListCtx::new(editor.draft, editor.validation, &id);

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

    offer_space_settings(editor, on_leave, move || {
        view! {
            <BackupCopy name=editor.name list=editor.draft />
        }
        .into_any()
    });
    let title = Signal::derive(move || editor.name.get());
    view! {
        <ListEditor title mode_label=tr("Online", "Online") switcher=true ctx
            invalid_note=tr("Gespeichert wird erst, wenn alle Eingaben gültig sind:", "It is only saved when all entries are valid:") on_close=on_home
            bar=move || view! {
                {sync_notices(editor)}
                {invite_card::<_, MealPlan>(editor, &mahlzeiten_core::SPACE_APP, tr("Wer kauft mit ein?", "Who shops with you?"), tr("Kochen", "Cooking"))}
            } status=move || sync_status(editor) />
    }
}
