//! The spaces of this device as app state: what an app's root needs to add,
//! open, switch and leave spaces, and to show the open one.

use leptos::prelude::*;
use leptos::task::spawn_local;
use spaces_core::device::{KnownSpace, SpaceList};
use spaces_core::links::{DeviceAccess, invite_expiry, invite_name, parse_access, parse_invite};

use crate::browser::{location_hash, replace_url, window};
use crate::components::gate::{Opened, Starter, space_gate};
use crate::device::{clear_key, load_access, load_spaces, store_access, store_grant, store_spaces, store_token_expiry};
use crate::editor::Doc;
use crate::offline::clear_copy;

/// The list of spaces, kept in local storage on every change.
#[derive(Clone, Copy)]
pub struct Spaces {
    pub list: RwSignal<SpaceList>,
}

impl Spaces {
    /// Loads the list and provides it as context (the editor keeps names up to date through it).
    pub fn load() -> Self {
        let spaces = Spaces { list: RwSignal::new(load_spaces()) };
        provide_context(spaces);
        spaces
    }

    fn change(&self, change: impl FnOnce(&mut SpaceList)) {
        self.list.update(change);
        store_spaces(&self.list.get_untracked());
    }

    /// Adds the space of an invitation and opens it. Its token also gives
    /// this device access, if it had none.
    pub fn join(&self, access: &DeviceAccess) {
        if load_access().is_none() {
            store_access(&access.token);
        }
        self.change(|l| l.add(access));
    }

    /// Joins the space of an invitation link (or its fragment) with what the
    /// link tells: the space's name and when the token expires. Its id; None if it is no invitation.
    pub fn join_link(&self, text: &str) -> Option<String> {
        let access = parse_invite(text)?;
        if let Some(expires) = invite_expiry(text) {
            store_token_expiry(&access.token, &expires);
        }
        self.join_named(&access, invite_name(text).as_deref());
        Some(access.space_id)
    }

    /// Like [`Spaces::join`], with the name the invitation gave, until the space tells its own.
    pub fn join_named(&self, access: &DeviceAccess, name: Option<&str>) {
        self.join(access);
        if let Some(name) = name
            && self.list.with_untracked(|l| l.get(&access.space_id).is_some_and(|k| k.label.is_empty()))
        {
            self.set_label(&access.space_id, name);
        }
    }

    /// Adds a space this device just created, under its name, and opens it.
    pub fn add_created(&self, access: &DeviceAccess, name: &str) {
        self.change(|l| {
            l.add(access);
            l.set_label(&access.space_id, name);
        });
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
        spawn_local(async move {
            clear_key(&id).await;
            clear_copy(&id).await;
        });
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

/// What a link opened in the browser brought.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Arrival {
    /// An invitation: the space was added and is the open one now.
    Invite,
    /// Access for this person: they can create spaces now.
    Access,
}

/// Takes an invite or access link from the address bar (removing the secret from it).
pub fn take_link_from_url(spaces: Spaces) -> Option<Arrival> {
    let hash = location_hash();
    let arrival = if spaces.join_link(&hash).is_some() {
        Arrival::Invite
    } else {
        store_grant(&parse_access(&hash)?);
        Arrival::Access
    };
    replace_url(&path_only());
    Some(arrival)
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
        // `get`, not `track`: a memo that was never read is never computed, so it would never change.
        if active_id.get().is_none() {
            return on_none();
        }
        let Some(known) = spaces.active() else { return on_none() };
        let id = known.id.clone();
        let leave = Callback::new(move |()| spaces.leave(&id));
        let label_id = known.id.clone();
        let on_label = move |label: String| spaces.set_label(&label_id, &label);
        space_gate(known, starter, on_label, leave, header, move |opened| workspace(opened, leave)).into_any()
    }
}
