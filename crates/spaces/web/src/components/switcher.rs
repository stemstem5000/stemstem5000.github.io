//! What an app offers for switching between the spaces of this device (see `app_menu`).

use leptos::prelude::*;
use spaces_core::device::SpaceList;

use crate::config::app;

/// What the menu needs; the app provides it as context around its views.
#[derive(Clone, Copy)]
pub struct SpaceNav {
    pub list: Signal<SpaceList>,
    /// Open the space with this id.
    pub select: Callback<String>,
}

pub fn provide_space_nav(nav: SpaceNav) {
    provide_context(nav);
}

/// A name for a space whose name is not known yet.
pub fn space_name(label: &str, id: &str) -> String {
    if label.is_empty() {
        format!("{} {}", super::start::capitalize(app().words().space), &id[..4.min(id.len())])
    } else {
        label.to_owned()
    }
}
