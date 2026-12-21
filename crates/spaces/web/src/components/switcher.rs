//! Switching between the spaces of this device, from the app's header.

use leptos::prelude::*;
use spaces_core::device::SpaceList;

use crate::config::app;

/// What the switcher needs; the app provides it as context around its views.
#[derive(Clone, Copy)]
pub struct SpaceNav {
    pub list: Signal<SpaceList>,
    /// Open the space with this id.
    pub select: Callback<String>,
    /// Add a space (invitation or request) or open a local file.
    pub add: Callback<()>,
}

pub fn provide_space_nav(nav: SpaceNav) {
    provide_context(nav);
}

const ADD: &str = "__add";

/// A name for a space whose name is not known yet.
pub fn space_name(label: &str, id: &str) -> String {
    if label.is_empty() { format!("{} {}", app().words.space, &id[..4.min(id.len())]) } else { label.to_owned() }
}

/// A menu with the spaces of this device and «Hinzufügen …». Nothing without [`SpaceNav`].
#[component]
pub fn SpaceSwitcher() -> impl IntoView {
    let Some(nav) = use_context::<SpaceNav>() else { return ().into_any() };
    let active = move || nav.list.with(|l| l.active.clone().unwrap_or_default());
    let change = move |ev: leptos::ev::Event| {
        let value = event_target_value(&ev);
        if value == ADD {
            // Back to the open space in the menu; the app shows where to add one.
            if let Some(select) =
                ev.target().and_then(|t| wasm_bindgen::JsCast::dyn_into::<web_sys::HtmlSelectElement>(t).ok())
            {
                select.set_value(&active());
            }
            nav.add.run(());
        } else {
            nav.select.run(value);
        }
    };
    view! {
        <label class="space-switcher">
            <span class="visually-hidden">{app().words.space}</span>
            // What shows: the name and an arrow, as wide as the name. The menu lies invisibly on top,
            // since a menu is as wide as its longest entry.
            <span class="space-switcher__name" aria-hidden="true">
                {move || nav.list.with(|l| {
                    l.active.as_deref().and_then(|id| l.spaces.iter().find(|s| s.id == id)).map(|s| space_name(&s.label, &s.id))
                })}
            </span>
            <select class="space-switcher__select" on:change=change prop:value=active>
                {move || nav.list.with(|l| l.spaces.iter().map(|s| {
                    let name = space_name(&s.label, &s.id);
                    view! { <option value=s.id.clone() selected=l.active.as_deref() == Some(s.id.as_str())>{name}</option> }
                }).collect_view())}
                <option value=ADD>"＋ Hinzufügen …"</option>
            </select>
        </label>
    }
    .into_any()
}
