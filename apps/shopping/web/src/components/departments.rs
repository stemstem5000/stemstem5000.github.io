//! The departments in the order of the shop, the shops, and what the list remembers.

use einkaufen_core::{
    NEVER, OTHER, add_department, add_shop, departments_in, forget_article, move_department, regulars,
    remove_department, remove_shop, rename_department, rename_shop, rhythm_text, set_rhythm, set_special, set_staple,
    short_day, suggested_shops,
};
use leptos::prelude::*;
use spaces_core::lang::tr;
use spaces_core::trf;
use spaces_web::components::reorder::DragHandle;
use spaces_web::components::sheet::sheet;

use super::parts::ShopChoice;
use crate::browser::random_id;
use crate::list_ctx::use_list;

#[component]
fn DepartmentRow(id: String, order: Memo<Vec<String>>) -> impl IntoView {
    let ctx = use_list();
    let id = StoredValue::new(id);
    let name = Memo::new(move |_| {
        ctx.list
            .with(|l| l.departments.iter().find(|d| id.with_value(|id| d.id == *id)).map(|d| d.shown_name().to_owned()))
            .unwrap_or_default()
    });
    let place = Signal::derive(move || {
        order.with(|ids| (id.with_value(|id| ids.iter().position(|o| o == id)).unwrap_or(0), ids.len()))
    });
    let step = move |by: isize| {
        let shop = untrack(|| ctx.supermarket());
        ctx.edit(|list| id.with_value(|id| move_department(list, shop.as_deref(), id, by)));
    };
    let removable = id.with_value(|id| id != OTHER);
    view! {
        <li class="department-row" data-sortable="">
            <input aria-label=tr("Name der Abteilung", "Name of the department") maxlength="100" prop:value=move || name.get()
                on:input=move |ev| ctx.edit(|list| id.with_value(|id| rename_department(list, id, &event_target_value(&ev)))) />
            <DragHandle name place on_move=step />
            <button type="button" class="button button--icon button--ghost button--danger" class:department-row__fixed=!removable
                aria-label=move || trf!("{} entfernen", "Remove {}", name.get()) disabled=!removable
                on:click=move |_| ctx.edit(|list| id.with_value(|id| remove_department(list, id)))>"✕"</button>
        </li>
    }
}

/// What was bought before: the suggestions while typing. Typing mistakes can go.
#[component]
fn KnownArticles() -> impl IntoView {
    let ctx = use_list();
    let count = Memo::new(move |_| ctx.list.with(|l| l.articles.len()));
    let open = RwSignal::new(false);
    let rows = move || {
        let mut names: Vec<String> = ctx.list.with(|l| l.articles.iter().map(|a| a.name.clone()).collect());
        names.sort_by_key(|n| n.to_lowercase());
        names
            .into_iter()
            .map(|name| {
                let label = trf!("{name} vergessen", "Forget {name}");
                let shown = name.clone();
                view! {
                    <li class="known__item">
                        {shown}
                        <button type="button" class="known__forget" aria-label=label
                            on:click=move |_| ctx.edit(|list| forget_article(list, &name))>"✕"</button>
                    </li>
                }
            })
            .collect_view()
    };
    view! {
        <section class="card">
            <h2>{tr("Gemerkte Artikel", "Remembered items")}</h2>
            <p class="muted">{tr("Was ihr gekauft oder in eine andere Abteilung verschoben habt. Daraus kommen die Vorschläge beim Eintippen.", "What you bought or moved to another department. The suggestions while typing come from here.")}</p>
            // Soon a long list, so it has a window of its own.
            <button type="button" class="button" disabled=move || count.get() == 0 on:click=move |_| open.set(true)>
                {move || match count.get() {
                    0 => tr("Noch keine", "None yet").to_owned(),
                    1 => tr("1 Artikel ansehen", "Show 1 item").to_owned(),
                    n => trf!("{n} Artikel ansehen", "Show {n} items"),
                }}
            </button>
            {sheet(open, tr("Gemerkte Artikel", "Remembered items"), move || view! { <ul class="known">{rows}</ul> })}
        </section>
    }
}

/// What is bought regularly, and how often.
#[component]
fn Regulars() -> impl IntoView {
    let ctx = use_list();
    let found = Memo::new(move |_| ctx.list.with(regulars));
    let rows = move || {
        found
            .get()
            .into_iter()
            .map(|regular| {
                let label = trf!("Nicht mehr an {} erinnern", "Stop reminding me of {}", regular.name);
                let last = regular
                    .last
                    .as_deref()
                    .map(|day| trf!(", zuletzt {}", ", last {}", short_day(day)))
                    .unwrap_or_default();
                let detail = format!("{}{last}", rhythm_text(regular.days));
                let name = regular.name.clone();
                view! {
                    <li class="regular">
                        <span>{regular.name} " " <span class="muted">{detail}</span></span>
                        <button type="button" class="known__forget" aria-label=label
                            on:click=move |_| ctx.edit(|list| set_rhythm(list, &name, Some(NEVER)))>"✕"</button>
                    </li>
                }
            })
            .collect_view()
    };
    view! {
        <section class="card">
            <h2>{tr("Regelmässig", "Regularly")}</h2>
            <p class="muted">
                {tr("Was ihr dreimal in ähnlichem Abstand gekauft habt, steht hier von selbst. Ist es wohl bald leer, schlägt ", "What you bought three times at similar intervals appears here by itself. When it is probably running out, ")}
                {tr("die Liste es vor. Wie oft, kannst du beim Artikel unter «⋯» auch selbst einstellen.", "the list suggests it. You can also set how often yourself, under “⋯” next to the item.")}
            </p>
            {move || found.with(Vec::is_empty).then(|| view! { <p class="muted">{tr("Noch nichts.", "Nothing yet.")}</p> })}
            <ul class="regulars">{rows}</ul>
        </section>
    }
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
            <input aria-label=tr("Name des Ladens", "Name of the shop") maxlength="100" prop:value=move || name.get()
                on:input=move |ev| ctx.edit(|list| id.with_value(|id| rename_shop(list, id, &event_target_value(&ev)))) />
            <button type="button" class="button button--icon button--ghost button--danger"
                aria-label=move || trf!("{} entfernen", "Remove {}", name.get())
                on:click=move |_| ctx.edit(|list| id.with_value(|id| remove_shop(list, id)))>"✕"</button>
            <label class="checkbox">
                <input type="checkbox" prop:checked=is_general on:change=move |ev| {
                    let special = !event_target_checked(&ev);
                    ctx.edit(|list| id.with_value(|id| set_special(list, id, special)));
                } />
                {tr("Supermarkt, hier gibt es alles", "Supermarket, has everything")}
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
            ctx.edit(|list| add_shop(list, &name, id));
            new_name.set(String::new());
        }
    };
    let suggested = Memo::new(move |_| ctx.list.with(suggested_shops));
    let suggestions = move || {
        let chips = suggested.get().into_iter().map(|name| {
            view! {
                <button type="button" class="chip" on:click=move |_| ctx.edit(|list| add_shop(list, name, random_id()))>
                    "+ " {name}
                </button>
            }
        });
        view! { <div class="chips shop-suggestions" role="group" aria-label=tr("Gängige Läden", "Common shops")>{chips.collect_view()}</div> }
    };
    view! {
        <section class="card">
            <h2>{tr("Läden", "Shops")}</h2>
            <p class="muted">
                {tr("Wo ihr einkauft, zum Beispiel Migros, Apotheke und Bäckerei. Was nicht aus dem Supermarkt kommt, steht auf ", "Where you shop, for example Migros, pharmacy and bakery. What is not from the supermarket is on ")}
                {tr("der Liste bei seinem Laden. Den Laden wählst du beim Artikel unter «⋯».", "the list under its shop. You choose the shop under “⋯” next to the item.")}
            </p>
            <ul class="department-rows">
                <For each=move || ids.get() key=|id| id.clone() children=|id| view! { <ShopRow id /> } />
            </ul>
            <form class="add__row" on:submit=add>
                <input aria-label=tr("Neuer Laden", "New shop") placeholder=tr("Neuer Laden, z. B. Apotheke", "New shop, e.g. pharmacy") maxlength="100"
                    prop:value=move || new_name.get() on:input=move |ev| new_name.set(event_target_value(&ev)) />
                <button type="submit" class="button" disabled=move || new_name.with(|n| n.trim().is_empty())>{tr("Hinzufügen", "Add")}</button>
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
    let new_name = RwSignal::new(String::new());
    let add = move |ev: leptos::ev::SubmitEvent| {
        ev.prevent_default();
        let name = new_name.get_untracked().trim().to_owned();
        if !name.is_empty() {
            ctx.edit(|list| set_staple(list, &name, true));
            new_name.set(String::new());
        }
    };
    let rows = move || {
        names
            .get()
            .into_iter()
            .map(|name| {
                let label = trf!("{name} nicht mehr immer im Haus", "{name} no longer always at home");
                let shown = name.clone();
                view! {
                    <li class="known__item">
                        {shown}
                        <button type="button" class="known__forget" aria-label=label
                            on:click=move |_| ctx.edit(|list| set_staple(list, &name, false))>"✕"</button>
                    </li>
                }
            })
            .collect_view()
    };
    view! {
        <section class="card">
            <h2>{tr("Immer im Haus", "Always at home")}</h2>
            <p class="muted">{tr("Ist beim Übernehmen aus Rezepten schon abgewählt.", "Already unticked when you add ingredients from recipes.")}</p>
            <ul class="known">{rows}</ul>
            <form class="add__row" on:submit=add>
                <input aria-label=tr("Immer im Haus", "Always at home") placeholder=tr("Z. B. Zucker", "E.g. sugar") maxlength="100"
                    prop:value=move || new_name.get() on:input=move |ev| new_name.set(event_target_value(&ev)) />
                <button type="submit" class="button" disabled=move || new_name.with(|n| n.trim().is_empty())>{tr("Hinzufügen", "Add")}</button>
            </form>
        </section>
    }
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
            ctx.edit(|list| add_department(list, &name, random_id()));
            new_name.set(String::new());
        }
    };
    view! {
        <div class="stack shopping">
            <Shops />
            <section class="card">
                <h2>{tr("Abteilungen", "Departments")}</h2>
                <p class="muted">{tr("In der Reihenfolge, in der ihr durch den Supermarkt geht. In welche Abteilung ein Artikel gehört, änderst du auf der Liste unter «⋯».", "In the order you walk through the supermarket. You change which department an item belongs to on the list, under “⋯”.")}</p>
                <ShopChoice all=tr("Üblich", "Usual") with_special=false />
                <ul class="department-rows">
                    <For each=move || ids.get() key=|id| id.clone() children=move |id| view! { <DepartmentRow id order=ids /> } />
                </ul>
                <form class="add__row" on:submit=add>
                    <input aria-label=tr("Neue Abteilung", "New department") placeholder=tr("Neue Abteilung", "New department") maxlength="100"
                        prop:value=move || new_name.get() on:input=move |ev| new_name.set(event_target_value(&ev)) />
                    <button type="submit" class="button" disabled=is_empty>{tr("Hinzufügen", "Add")}</button>
                </form>
            </section>
            <Regulars />
            <Staples />
            <KnownArticles />
        </div>
    }
}
