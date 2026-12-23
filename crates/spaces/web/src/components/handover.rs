//! Links from an open online space to another app that reads it there. What
//! was just changed is saved first, so the other app sees it.

use std::time::Duration;

use leptos::prelude::*;
use leptos::task::spawn_local;

use crate::browser::{pause, window};
use crate::editor::{Doc, SpaceEditor, SyncStatus};

/// The open space, for links to it. Only provided while working online.
#[derive(Clone, Copy)]
pub struct Handover {
    pub space_id: StoredValue<String>,
    status: Memo<SyncStatus>,
    save: Callback<()>,
}

pub fn provide_handover<D: Doc>(editor: SpaceEditor<D>) {
    provide_context(Handover {
        space_id: StoredValue::new(editor.space.with_value(|s| s.id.clone())),
        status: editor.status,
        save: Callback::new(move |()| editor.save_now()),
    });
}

pub fn use_handover() -> Option<Handover> {
    use_context::<Handover>()
}

impl Handover {
    /// Opens `href` once everything is saved, or after a few seconds anyway.
    async fn open(self, href: String) {
        self.save.run(());
        for _ in 0..50 {
            pause(Duration::from_millis(100)).await;
            match self.status.try_get_untracked() {
                Some(SyncStatus::Pending | SyncStatus::Saving) => {}
                _ => break,
            }
        }
        let _ = window().location().assign(&href);
    }
}

/// A button that leads to another app.
#[component]
pub fn HandoverLink(handover: Handover, href: String, label: &'static str) -> impl IntoView {
    let target = href.clone();
    let click = move |ev: leptos::ev::MouseEvent| {
        if handover.status.get_untracked() != SyncStatus::Saved {
            ev.prevent_default();
            spawn_local(handover.open(target.clone()));
        }
    };
    view! { <a class="button" href=href on:click=click>{label}</a> }
}
