//! The departments in the order of the shop, and what the list remembers.

use einkaufen_core::{
    OTHER, add_department, forget_article, move_department, remove_department, rename_department, set_staple,
};
use leptos::prelude::*;
use spaces_web::components::workspace::fold;

use crate::browser::random_id;
use crate::list_ctx::use_list;

#[component]
fn DepartmentRow(id: String) -> impl IntoView {
    let ctx = use_list();
    let id = StoredValue::new(id);
    let name = Memo::new(move |_| {
        ctx.list
            .with(|l| l.departments.iter().find(|d| id.with_value(|id| d.id == *id)).map(|d| d.name.clone()))
            .unwrap_or_default()
    });
    let is_at = move |last: bool| {
        ctx.list.with(|l| {
            let end = if last { l.departments.last() } else { l.departments.first() };
            end.is_some_and(|d| id.with_value(|id| d.id == *id))
        })
    };
    let step = move |by: isize| ctx.edit_step(|list| id.with_value(|id| move_department(list, id, by)));
    let removable = id.with_value(|id| id != OTHER);
    view! {
        <li class="department-row">
            <input aria-label="Name der Abteilung" maxlength="100" prop:value=move || name.get()
                on:input=move |ev| ctx.edit(|list| id.with_value(|id| rename_department(list, id, &event_target_value(&ev))))
                on:change=move |_| ctx.step_done() />
            <button type="button" class="button button--icon" aria-label=move || format!("{} nach oben", name.get())
                disabled=move || is_at(false) on:click=move |_| step(-1)>"↑"</button>
            <button type="button" class="button button--icon" aria-label=move || format!("{} nach unten", name.get())
                disabled=move || is_at(true) on:click=move |_| step(1)>"↓"</button>
            <button type="button" class="button button--icon button--ghost button--danger" class:department-row__fixed=!removable
                aria-label=move || format!("{} entfernen", name.get()) disabled=!removable
                on:click=move |_| ctx.edit_step(|list| id.with_value(|id| remove_department(list, id)))>"✕"</button>
        </li>
    }
}

/// What was bought before: the suggestions while typing. Typing mistakes can go.
#[component]
fn KnownArticles() -> impl IntoView {
    let ctx = use_list();
    let count = Signal::derive(move || match ctx.list.with(|l| l.articles.len()) {
        0 => "noch keine".to_owned(),
        n => n.to_string(),
    });
    let rows = move || {
        let mut names: Vec<String> = ctx.list.with(|l| l.articles.iter().map(|a| a.name.clone()).collect());
        names.sort_by_key(|n| n.to_lowercase());
        names
            .into_iter()
            .map(|name| {
                let label = format!("{name} vergessen");
                let shown = name.clone();
                view! {
                    <li class="known__item">
                        {shown}
                        <button type="button" class="known__forget" aria-label=label
                            on:click=move |_| ctx.edit_step(|list| forget_article(list, &name))>"✕"</button>
                    </li>
                }
            })
            .collect_view()
    };
    fold(
        "Gemerkte Artikel",
        count,
        view! {
            <p class="muted">"Was ihr gekauft oder in eine andere Abteilung verschoben habt. Daraus kommen die Vorschläge beim Eintippen."</p>
            <ul class="known">{rows}</ul>
        },
    )
}

/// What is not taken over from recipes.
#[component]
fn Staples() -> impl IntoView {
    let ctx = use_list();
    let names = Memo::new(move |_| ctx.list.with(|l| l.staples()));
    let count = Signal::derive(move || names.with(|n| if n.is_empty() { "nichts".to_owned() } else { n.join(", ") }));
    let new_name = RwSignal::new(String::new());
    let add = move |ev: leptos::ev::SubmitEvent| {
        ev.prevent_default();
        let name = new_name.get_untracked().trim().to_owned();
        if !name.is_empty() {
            ctx.edit_step(|list| set_staple(list, &name, true));
            new_name.set(String::new());
        }
    };
    let rows = move || {
        names
            .get()
            .into_iter()
            .map(|name| {
                let label = format!("{name} nicht mehr immer im Haus");
                let shown = name.clone();
                view! {
                    <li class="known__item">
                        {shown}
                        <button type="button" class="known__forget" aria-label=label
                            on:click=move |_| ctx.edit_step(|list| set_staple(list, &name, false))>"✕"</button>
                    </li>
                }
            })
            .collect_view()
    };
    fold(
        "Immer im Haus",
        count,
        view! {
            <p class="muted">"Ist beim Übernehmen aus Rezepten schon abgewählt."</p>
            <ul class="known">{rows}</ul>
            <form class="add__row" on:submit=add>
                <input aria-label="Immer im Haus" placeholder="Z. B. Zucker" maxlength="100"
                    prop:value=move || new_name.get() on:input=move |ev| new_name.set(event_target_value(&ev)) />
                <button type="submit" class="button" disabled=move || new_name.with(|n| n.trim().is_empty())>"Hinzufügen"</button>
            </form>
        },
    )
}

#[component]
pub fn Departments() -> impl IntoView {
    let ctx = use_list();
    let ids = Memo::new(move |_| ctx.list.with(|l| l.departments.iter().map(|d| d.id.clone()).collect::<Vec<_>>()));
    let new_name = RwSignal::new(String::new());
    let is_empty = move || new_name.with(|n| n.trim().is_empty());
    let add = move |ev: leptos::ev::SubmitEvent| {
        ev.prevent_default();
        let name = new_name.get_untracked();
        if !name.trim().is_empty() {
            ctx.edit_step(|list| add_department(list, &name, random_id()));
            new_name.set(String::new());
        }
    };
    view! {
        <div class="stack shopping">
            <section class="card">
                <h2>"Abteilungen"</h2>
                <p class="muted">"In der Reihenfolge, in der ihr durch den Laden geht. In welche Abteilung ein Artikel gehört, änderst du auf der Liste unter «⋯»."</p>
                <ul class="department-rows">
                    <For each=move || ids.get() key=|id| id.clone() children=|id| view! { <DepartmentRow id /> } />
                </ul>
                <form class="add__row" on:submit=add>
                    <input aria-label="Neue Abteilung" placeholder="Neue Abteilung" maxlength="100"
                        prop:value=move || new_name.get() on:input=move |ev| new_name.set(event_target_value(&ev)) />
                    <button type="submit" class="button" disabled=is_empty>"Hinzufügen"</button>
                </form>
            </section>
            <Staples />
            <KnownArticles />
        </div>
    }
}
