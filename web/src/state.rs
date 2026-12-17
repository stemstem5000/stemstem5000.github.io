//! The spaces of this device as app state: what an app's root needs to add,
//! open, switch and leave spaces, and to show the open one.

use leptos::prelude::*;
use leptos::task::spawn_local;
use spaces_core::device::{KnownSpace, SpaceList};
use spaces_core::links::{DeviceAccess, parse_invite};

use crate::browser::{location_hash, replace_url, window};
use crate::components::gate::{Opened, Starter, space_gate};
use crate::device::{clear_key, load_spaces, store_spaces};
use crate::editor::Doc;

/// The list of spaces, kept in local storage on every change.
#[derive(Clone, Copy)]
pub struct Spaces {
    pub list: RwSignal<SpaceList>,
}

impl Spaces {
    pub fn load() -> Self {
        Spaces { list: RwSignal::new(load_spaces()) }
    }

    fn change(&self, change: impl FnOnce(&mut SpaceList)) {
        self.list.update(change);
        store_spaces(&self.list.get_untracked());
    }

    /// Adds the space of an invitation and opens it.
    pub fn join(&self, access: &DeviceAccess) {
        self.change(|l| l.add(access));
    }

    pub fn activate(&self, id: &str) {
        self.change(|l| {
            l.activate(id);
        });
    }

    /// Removes the space and its key from this device; the next one is opened.
    pub fn leave(&self, id: &str) {
        self.change(|l| l.remove(id));
        let id = id.to_owned();
        spawn_local(async move { clear_key(&id).await });
    }

    pub fn set_label(&self, id: &str, label: &str) {
        if self.list.try_update(|l| l.set_label(id, label)).unwrap_or(false) {
            store_spaces(&self.list.get_untracked());
        }
    }

    pub fn active(&self) -> Option<KnownSpace> {
        self.list.with_untracked(|l| l.active().cloned())
    }

    pub fn all(&self) -> Vec<KnownSpace> {
        self.list.with_untracked(|l| l.spaces.clone())
    }
}

/// The address without fragment, for clearing secrets from the address bar.
pub fn path_only() -> String {
    let location = window().location();
    format!("{}{}", location.pathname().unwrap_or_default(), location.search().unwrap_or_default())
}

/// An invite link opened in the browser: removes the secret from the address bar and returns it.
pub fn take_invite_from_url() -> Option<DeviceAccess> {
    let access = parse_invite(&location_hash())?;
    replace_url(&path_only());
    Some(access)
}

/// The open space of `spaces`: its gate, then its workspace. Built anew when
/// another space is opened. `on_none` is shown when no space is open.
pub fn active_space<D: Doc, V: IntoView + 'static>(
    spaces: Spaces,
    starter: Starter<D>,
    on_none: impl Fn() -> AnyView + Send + Sync + 'static,
    header: impl Fn() -> AnyView + Copy + Send + Sync + 'static,
    workspace: impl Fn(Opened<D>, Callback<()>) -> V + Copy + Send + Sync + 'static,
) -> impl IntoView {
    let active_id = Memo::new(move |_| spaces.list.with(|l| l.active.clone()));
    move || {
        active_id.track();
        let Some(known) = spaces.active() else { return on_none() };
        let id = known.id.clone();
        let leave = Callback::new(move |()| spaces.leave(&id));
        let label_id = known.id.clone();
        let on_label = move |label: String| spaces.set_label(&label_id, &label);
        space_gate(known, starter, on_label, leave, header, move |opened| workspace(opened, leave)).into_any()
    }
}
