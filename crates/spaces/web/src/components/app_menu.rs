//! The button at the left of every app's header: the app's icon and what is
//! open. Its menu switches between the spaces, leads to the start page and to
//! the settings, and to the other apps unless this one is installed on its own.

use leptos::prelude::*;
use spaces_core::app::ALL_APPS;

use super::start::gear_icon;
use super::switcher::{SpaceNav, space_name};
use crate::config::app;
use crate::launch::{go_to_hub, is_alone, switch_to};
use crate::mode::{SETTINGS_HASH, is_online};

/// Whether a click asks for a new tab or window; the browser handles that.
fn opens_elsewhere(ev: &leptos::ev::MouseEvent) -> bool {
    ev.meta_key() || ev.ctrl_key() || ev.shift_key() || ev.alt_key()
}

/// `title` is what is open, by default the name of the open space. `on_start`
/// leads to the start page and is missing there; `start_label` says what for.
#[component]
pub fn AppMenu(
    #[prop(optional, into)] title: Option<Signal<String>>,
    #[prop(optional, into)] on_start: Option<Callback<()>>,
    #[prop(default = "Hinzufügen …")] start_label: &'static str,
    /// With the spaces to choose from. Not while a file is open: leaving that is its own step.
    #[prop(default = true)]
    spaces: bool,
) -> impl IntoView {
    let nav = use_context::<SpaceNav>().filter(|_| spaces);
    let open = RwSignal::new(false);
    let button = NodeRef::<leptos::html::Button>::new();
    let close = move || {
        open.set(false);
        if let Some(button) = button.get_untracked() {
            let _ = button.focus();
        }
    };
    let name = move || match title {
        Some(title) => title.get(),
        None => nav
            .and_then(|nav| nav.list.with(|l| l.active().map(|s| space_name(&s.label, &s.id))))
            .unwrap_or_else(|| app().title.to_owned()),
    };
    let space_items = move || {
        let nav = nav.filter(|_| is_online())?;
        // On the start page nothing is open.
        let active = nav.list.with(|l| l.active.clone()).filter(|_| on_start.is_some());
        let items = nav.list.with(|l| {
            l.spaces
                .iter()
                .map(|s| {
                    let (id, current) = (s.id.clone(), active.as_deref() == Some(s.id.as_str()));
                    let choose = move |_| {
                        close();
                        if !current {
                            nav.select.run(id.clone());
                        }
                    };
                    view! {
                        <button type="button" class="app-menu__item" aria-current=current.then_some("true") on:click=choose>
                            <span class="app-menu__mark" aria-hidden="true">{current.then_some("✓")}</span>
                            <span class="app-menu__text">{space_name(&s.label, &s.id)}</span>
                        </button>
                    }
                })
                .collect_view()
        });
        Some(items)
    };
    let other_apps = move || {
        (!is_alone()).then(|| {
            let links = ALL_APPS
                .iter()
                .filter(|other| other.dir != app().data_dir)
                .map(|other| {
                    let open_other = move |ev: leptos::ev::MouseEvent| {
                        if !opens_elsewhere(&ev) {
                            ev.prevent_default();
                            open.set(false);
                            switch_to(&other.href());
                        }
                    };
                    view! {
                        <a class="app-menu__app" href=other.href() on:click=open_other>
                            <img src=other.icon() alt="" width="40" height="40" />
                            <span>{other.title}</span>
                        </a>
                    }
                })
                .collect_view();
            let to_hub = move |ev: leptos::ev::MouseEvent| {
                if !opens_elsewhere(&ev) {
                    ev.prevent_default();
                    open.set(false);
                    go_to_hub();
                }
            };
            view! {
                <div class="app-menu__apps">{links}</div>
                <a class="app-menu__item" href="/" on:click=to_hub>
                    <span class="app-menu__mark" aria-hidden="true">"←"</span>
                    <span class="app-menu__text">"Alle Apps"</span>
                </a>
            }
        })
    };
    let panel = move || {
        open.get().then(|| {
            view! {
                <div class="app-menu__backdrop" on:click=move |_| close()></div>
                <nav class="app-menu__panel" aria-label=format!("Menü {}", app().title)>
                    {space_items}
                    {on_start.map(|start| view! {
                        <button type="button" class="app-menu__item" on:click=move |_| { close(); start.run(()); }>
                            <span class="app-menu__mark" aria-hidden="true">{if spaces { "＋" } else { "✕" }}</span>
                            <span class="app-menu__text">{start_label}</span>
                        </button>
                        <hr class="app-menu__line" />
                    })}
                    <a class="app-menu__item" href=SETTINGS_HASH on:click=move |_| open.set(false)>
                        <span class="app-menu__mark" aria-hidden="true">{gear_icon()}</span>
                        <span class="app-menu__text">"Konto und Einstellungen"</span>
                    </a>
                    {other_apps}
                </nav>
            }
        })
    };
    // On the window: Safari does not focus a button when it is clicked.
    let on_key = window_event_listener(leptos::ev::keydown, move |ev| {
        if ev.key() == "Escape" && open.get_untracked() {
            close();
        }
    });
    on_cleanup(move || on_key.remove());
    view! {
        <div class="app-menu">
            <h1 class="app-menu__title">
                <button type="button" class="app-menu__button" node_ref=button aria-haspopup="true"
                    aria-expanded=move || open.get().to_string() on:click=move |_| open.update(|o| *o = !*o)>
                    <img class="app-menu__icon" src=format!("/{}/icon-192.png", app().data_dir) alt=app().title width="32" height="32" />
                    <span class="app-menu__name">{name}</span>
                    <span class="app-menu__arrow" aria-hidden="true">"▾"</span>
                </button>
            </h1>
            {panel}
        </div>
    }
}
