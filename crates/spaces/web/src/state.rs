//! The spaces of this device as app state: what an app's root needs to add,
//! open, switch and leave spaces, and to show the open one. With an account,
//! the list follows the account's keyring: spaces added on another device show
//! up here, and leaving a space takes it out of the account.

use leptos::prelude::*;
use leptos::task::spawn_local;
use spaces_core::device::{KnownSpace, SpaceList};
use spaces_core::links::{DeviceAccess, INVITATIONS_HASH, is_old_invite, parse_access, parse_request};

use spaces_core::AppMode;
use spaces_core::account::Keyring;

use crate::account::{current, noted_apps, remove_space, rename_space, signed_in_user};
use crate::browser::{is_visible, load_setting, location_hash, remove_setting, replace_url, store_setting, window};
use crate::components::gate::{Opened, Starter, space_gate};
use crate::components::invitations::load_waiting;
use crate::config::{SpaceApp, app};
use crate::device::{clear_key, drop_old_tokens, load_access, load_spaces, store_grant, store_spaces};
use crate::editor::Doc;
use crate::invites::Waiting;
use crate::launch::switch_to;
use crate::mode::{SIGN_IN_HASH, is_online, set_mode};
use crate::offline::clear_copy;

/// Adds the keyring's spaces of one app (`data_dir`) a device list lacks and
/// drops those taken out of the account.
fn merge_keyring(list: &mut SpaceList, keyring: &Keyring, data_dir: &str, token: &str) {
    for entry in keyring.spaces.iter().filter(|e| e.app == data_dir) {
        if entry.removed {
            if list.contains(&entry.id) {
                list.remove(&entry.id);
            }
        } else if !list.contains(&entry.id) {
            let active = list.active.clone();
            list.add(&DeviceAccess { space_id: entry.id.clone(), token: token.to_owned() });
            list.set_label(&entry.id, &entry.name);
            list.active = active.or_else(|| Some(entry.id.clone()));
        }
    }
}

/// Brings the lists of the other apps used on this device up to date with the keyring.
fn fill_other_lists(keyring: &Keyring, token: &str) {
    for (prefix, dir) in noted_apps().into_iter().filter(|(p, _)| p != app().storage_prefix) {
        let key = format!("{prefix}:spaces");
        let mut list = SpaceList::load(load_setting(&key).as_deref(), None);
        let before = list.to_json();
        merge_keyring(&mut list, keyring, &dir, token);
        if list.to_json() != before {
            store_setting(&key, &list.to_json());
        }
    }
}

/// Fills the space lists of all apps used on this device from the signed-in
/// account (the hub does this, so the apps show their spaces at once).
pub async fn fill_space_lists() {
    let (Ok(Some(account)), Some(token)) = (current().await, load_access()) else { return };
    let mut list = load_spaces();
    merge_keyring(&mut list, &account.keyring, app().data_dir, &token);
    store_spaces(&list);
    fill_other_lists(&account.keyring, &token);
}

/// Another app then opens this space first on this device.
pub fn activate_space_of(other: &SpaceApp, id: &str) {
    let key = other.key("spaces");
    let mut list = SpaceList::load(load_setting(&key).as_deref(), None);
    if list.activate(id) {
        store_setting(&key, &list.to_json());
    }
}

/// The list of spaces, kept in local storage on every change.
#[derive(Clone, Copy)]
pub struct Spaces {
    pub list: RwSignal<SpaceList>,
    /// Who is signed in on this device; online spaces need an account.
    pub user: RwSignal<Option<String>>,
    /// Invitations this person has not answered yet, to spaces of any app.
    pub waiting: RwSignal<Vec<Waiting>>,
    /// A link of earlier versions with a space's key was opened: says that it is no use any more.
    pub old_link: RwSignal<bool>,
}

impl Spaces {
    /// Loads the list and provides it as context (the editor keeps names up to
    /// date through it). With an account, brings the list up to date with it.
    pub fn load() -> Self {
        drop_old_tokens();
        let spaces = Spaces {
            list: RwSignal::new(load_spaces()),
            user: RwSignal::new(signed_in_user()),
            waiting: RwSignal::new(Vec::new()),
            old_link: RwSignal::new(false),
        };
        provide_context(spaces);
        // Left by earlier versions: invitation links with a space's key.
        remove_setting(&app().key("pending-invite"));
        for space in spaces.all() {
            remove_setting(&app().key(&format!("invite-key:{}", space.id)));
        }
        spaces.sync();
        spaces.look_for_invitations();
        let back = window_event_listener_untyped("visibilitychange", move |_| {
            if is_visible() {
                spaces.look_for_invitations();
            }
        });
        on_cleanup(move || back.remove());
        spaces
    }

    /// Adds the account's spaces of this app this device does not list yet,
    /// and drops those taken out of the account elsewhere.
    pub fn sync(&self) {
        let spaces = *self;
        spawn_local(async move {
            let Ok(account) = current().await else { return }; // offline: the list stays as it is
            // Set only on a change: the open space is built anew when it changes.
            let user = account.as_ref().map(|a| a.username.clone());
            if spaces.user.try_with_untracked(|u| *u != user) == Some(true) {
                spaces.user.try_set(user);
            }
            let (Some(account), Some(token)) = (account, load_access()) else { return };
            spaces.list.try_update(|list| merge_keyring(list, &account.keyring, app().data_dir, &token));
            store_spaces(&spaces.list.get_untracked());
            // The other apps then show their spaces at once, too.
            fill_other_lists(&account.keyring, &token);
        });
    }

    /// Reads which invitations wait, unless the app works locally here.
    pub fn look_for_invitations(&self) {
        if is_online() {
            load_waiting(self.waiting);
        }
    }

    /// After signing in: shows the account's spaces and the invitations that wait.
    pub fn signed_in(&self, username: String) {
        self.user.set(Some(username));
        self.sync();
        self.look_for_invitations();
    }

    fn change(&self, change: impl FnOnce(&mut SpaceList)) {
        self.list.update(change);
        store_spaces(&self.list.get_untracked());
    }

    /// Adds a space just created or accepted, under its name, and opens it.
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

    /// Removes the space and its key from this device and from the account
    /// (so from the person's other devices too); the next one is opened.
    pub fn leave(&self, id: &str) {
        self.change(|l| l.remove(id));
        let id = id.to_owned();
        spawn_local(async move {
            let _ = remove_space(&id).await;
            clear_key(&id).await;
            clear_copy(&id).await;
        });
    }

    pub fn set_label(&self, id: &str, label: &str) {
        if self.list.try_update(|l| l.set_label(id, label)).unwrap_or(false) {
            store_spaces(&self.list.get_untracked());
        }
        let (id, label) = (id.to_owned(), label.to_owned());
        spawn_local(async move {
            let _ = rename_space(&id, &label).await;
        });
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

/// Takes a link from the address bar: access for this person (removing the
/// secret from it), or the way to the invitations that wait. True if there was
/// one; it leads to the start page. Whoever opens such a link wants to work
/// online, so an app set to local is set back. The admin area and requests for
/// access are in the hub: their old addresses in an app lead there.
pub fn take_link_from_url(spaces: Spaces) -> bool {
    let hash = location_hash();
    if hash == "#admin" || parse_request(&hash).is_some() {
        switch_to(&format!("/{hash}"));
        return true;
    }
    let old = is_old_invite(&hash);
    if let Some(grant) = parse_access(&hash) {
        store_grant(&grant);
    } else if !old && hash != INVITATIONS_HASH {
        return false;
    }
    spaces.old_link.set(old);
    set_mode(app(), AppMode::Online);
    replace_url(&path_only());
    if !old && spaces.user.get_untracked().is_none() {
        // Shows the page for creating the account or signing in.
        let _ = window().location().set_hash(SIGN_IN_HASH);
    }
    spaces.look_for_invitations();
    true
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
    // Only signing in or out counts here: the open space is not built anew when the account is checked again.
    let signed_in = Memo::new(move |_| spaces.user.with(Option::is_some));
    move || {
        // `get`, not `track`: a memo that was never read is never computed, so it would never change.
        // Online spaces need an account: without, the start page works locally.
        if active_id.get().is_none() || !signed_in.get() {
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
