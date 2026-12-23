//! The open online space for what another app needs of it. What was just
//! changed is saved first, so reading it from the repository finds it.

use std::time::Duration;

use leptos::prelude::*;

use crate::browser::pause;
use crate::editor::{Doc, SpaceEditor, SyncStatus};

/// The open space, for handing it over. Only provided while working online.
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
    /// Waits until everything is saved, a few seconds at most.
    pub async fn settle(self) {
        if self.status.try_get_untracked() == Some(SyncStatus::Saved) {
            return;
        }
        self.save.run(());
        for _ in 0..50 {
            pause(Duration::from_millis(100)).await;
            match self.status.try_get_untracked() {
                Some(SyncStatus::Pending | SyncStatus::Saving) => {}
                _ => break,
            }
        }
    }
}
