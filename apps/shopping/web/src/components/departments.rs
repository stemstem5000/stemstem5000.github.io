//! The departments in the order of the shop, the shops, and what the list remembers.

use einkaufen_core::{
    NEVER, OTHER, add_department, add_shop, departments_in, forget_article, move_department, regulars,
    remove_department, remove_shop, rename_department, rename_shop, rhythm_text, set_rhythm, set_special, set_staple,
    short_day, suggested_shops,
};
use leptos::prelude::*;
use spaces_web::components::workspace::fold;

use super::parts::ShopChoice;
use crate::browser::random_id;
use crate::list_ctx::use_list;

#[component]
fn DepartmentRow(id: String, order: Memo<Vec<String>>) -> impl IntoView {
    let ctx = use_list();
    let id = StoredValue::new(id);
    let name = Memo::new(move |_| {
        ctx.list
            .with(|l| l.departments.iter().find(|d| id.with_value(|id| d.id == *id)).map(|d| d.name.clone()))
            .unwrap_or_default()
    });
    let is_at = move |last: bool| {
        order.with(|ids| {
            let end = if last { ids.last() } else { ids.first() };
            end.is_some_and(|end| id.with_value(|id| end == id))
        })
    };
    let step = move |by: isize| {
        let shop = untrack(|| ctx.supermarket());
        ctx.edit_step(|list| id.with_value(|id| move_department(list, shop.as_deref(), id, by)));
    };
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

/// What is bought regularly, and how often.
#[component]
fn Regulars() -> impl IntoView {
    let ctx = use_list();
    let found = Memo::new(move |_| ctx.list.with(regulars));
    let count = Signal::derive(move || match found.with(Vec::len) {
        0 => "noch nichts".to_owned(),
        n => n.to_string(),
    });
    let rows = move || {
        found
            .get()
            .into_iter()
            .map(|regular| {
                let label = format!("Nicht mehr an {} erinnern", regular.name);
                let last =
                    regular.last.as_deref().map(|day| format!(", zuletzt {}", short_day(day))).unwrap_or_default();
                let detail = format!("{}{last}", rhythm_text(regular.days));
                let name = regular.name.clone();
                view! {
                    <li class="regular">
                        <span>{regular.name} " " <span class="muted">{detail}</span></span>
                        <button type="button" class="known__forget" aria-label=label
                            on:click=move |_| ctx.edit_step(|list| set_rhythm(list, &name, Some(NEVER)))>"✕"</button>
                    </li>
                }
            })
            .collect_view()
    };
    fold(
        "Regelmässig",
        count,
        view! {
            <p class="muted">
                "Was ihr dreimal in ähnlichem Abstand gekauft habt, steht hier von selbst. Ist es wohl bald leer, schlägt "
                "die Liste es vor. Wie oft, kannst du beim Artikel unter «⋯» auch selbst einstellen."
            </p>
            <ul class="regulars">{rows}</ul>
        },
    )
}

#[component]
fn ShopRow(id: String) -> impl IntoView {
    let ctx = use_list();
    let id = StoredValue::new(id);
    let name = Memo::new(move |_| {
        ctx.list
            .with(|l| l.shops.iter().find(|s| id.with_value(|id| s.id == *id)).map(|s| s.name.clone()))
            .unwrap_or_default()
    });
    let is_general = move || ctx.list.with(|l| l.shops.iter().any(|s| id.with_value(|id| s.id == *id) && !s.special));
    view! {
        <li class="department-row shop-row">
            <input aria-label="Name des Ladens" maxlength="100" prop:value=move || name.get()
                on:input=move |ev| ctx.edit(|list| id.with_value(|id| rename_shop(list, id, &event_target_value(&ev))))
                on:change=move |_| ctx.step_done() />
            <button type="button" class="button button--icon button--ghost button--danger"
                aria-label=move || format!("{} entfernen", name.get())
                on:click=move |_| ctx.edit_step(|list| id.with_value(|id| remove_shop(list, id)))>"✕"</button>
            <label class="checkbox">
                <input type="checkbox" prop:checked=is_general on:change=move |ev| {
                    let special = !event_target_checked(&ev);
                    ctx.edit_step(|list| id.with_value(|id| set_special(list, id, special)));
                } />
                "Supermarkt, hier gibt es alles"
            </label>
        </li>
    }
}

/// The shops: supermarkets with an order of their own, and special ones.
#[component]
fn Shops() -> impl IntoView {
    let ctx = use_list();
    let ids = Memo::new(move |_| ctx.list.with(|l| l.shops.iter().map(|s| s.id.clone()).collect::<Vec<_>>()));
    let new_name = RwSignal::new(String::new());
    let add = move |ev: leptos::ev::SubmitEvent| {
        ev.prevent_default();
        let name = new_name.get_untracked();
        if !name.trim().is_empty() {
            let id = random_id();
            ctx.edit_step(|list| add_shop(list, &name, id));
            new_name.set(String::new());
        }
    };
    let suggested = Memo::new(move |_| ctx.list.with(suggested_shops));
    let suggestions = move || {
        let chips = suggested.get().into_iter().map(|name| {
            view! {
                <button type="button" class="chip" on:click=move |_| ctx.edit_step(|list| add_shop(list, name, random_id()))>
                    "+ " {name}
                </button>
            }
        });
        view! { <div class="chips shop-suggestions" role="group" aria-label="Gängige Läden">{chips.collect_view()}</div> }
    };
    view! {
        <section class="card">
            <h2>"Läden"</h2>
            <p class="muted">
                "Wo ihr einkauft, zum Beispiel Migros, Apotheke und Bäckerei. Was nicht aus dem Supermarkt kommt, steht auf "
                "der Liste bei seinem Laden. Den Laden wählst du beim Artikel unter «⋯»."
            </p>
            <ul class="department-rows">
                <For each=move || ids.get() key=|id| id.clone() children=|id| view! { <ShopRow id /> } />
            </ul>
            <form class="add__row" on:submit=add>
                <input aria-label="Neuer Laden" placeholder="Neuer Laden, z. B. Apotheke" maxlength="100"
                    prop:value=move || new_name.get() on:input=move |ev| new_name.set(event_target_value(&ev)) />
                <button type="submit" class="button" disabled=move || new_name.with(|n| n.trim().is_empty())>"Hinzufügen"</button>
            </form>
            {suggestions}
        </section>
    }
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
    let ids = Memo::new(move |_| {
        // A special shop has no order: then the usual one.
        let shop = ctx.supermarket();
        ctx.list.with(|l| departments_in(l, shop.as_deref()).into_iter().map(|d| d.id).collect::<Vec<_>>())
    });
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
            <Shops />
            <section class="card">
                <h2>"Abteilungen"</h2>
                <p class="muted">"In der Reihenfolge, in der ihr durch den Supermarkt geht. In welche Abteilung ein Artikel gehört, änderst du auf der Liste unter «⋯»."</p>
                <ShopChoice all="Üblich" with_special=false />
                <ul class="department-rows">
                    <For each=move || ids.get() key=|id| id.clone() children=move |id| view! { <DepartmentRow id order=ids /> } />
                </ul>
                <form class="add__row" on:submit=add>
                    <input aria-label="Neue Abteilung" placeholder="Neue Abteilung" maxlength="100"
                        prop:value=move || new_name.get() on:input=move |ev| new_name.set(event_target_value(&ev)) />
                    <button type="submit" class="button" disabled=is_empty>"Hinzufügen"</button>
                </form>
            </section>
            <Regulars />
            <Staples />
            <KnownArticles />
        </div>
    }
}
