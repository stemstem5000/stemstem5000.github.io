//! Taking ingredients over from Kochen and Backen: choose by name, or come
//! with a link from there (apps of before they did it themselves), then
//! deselect what is in the house. Recipes are read in their own app, here are
//! only their names.

use spaces_core::lang::tr;
use spaces_core::trf;
use std::collections::BTreeMap;

use einkaufen_core::{Dish, short_day};
use leptos::prelude::*;
use leptos::task::spawn_local;
use recipes::shopping_link::ToShopping;
use take_over::check::{Check, Taken};
use take_over::sources::{Sources, load, load_problem, pick};

use super::parts::{CloseButton, Modal};
use crate::browser::local_today;
use crate::list_ctx::use_list;

/// Why the dialog is open: to choose here, or for something sent by another app.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Take {
    Choose,
    Sent(ToShopping),
}

/// What waits to be taken over; the open list shows the dialog for it.
#[derive(Clone, Copy)]
pub struct Waiting(pub RwSignal<Option<Take>>);

#[derive(Clone, PartialEq)]
enum Step {
    Loading,
    Failed(String),
    /// Nothing to take over, and why.
    Nothing(&'static str),
    Choose(Sources),
    Check(Vec<Dish>),
}

/// Identifies a dish in the selection: the same one may be planned twice.
fn dish_key(source: usize, dish: &Dish) -> String {
    match &dish.planned {
        Some(p) => format!("{source}|{}|{}|{}", p.entry.date, p.entry.slot, dish.id),
        None => format!("{source}|{}", dish.id),
    }
}

#[component]
fn DishRow(dish: Dish, taken: bool, chosen: RwSignal<BTreeMap<String, Dish>>, key: String) -> impl IntoView {
    let hint = if taken { Some(tr("schon übernommen", "already added")) } else { dish.hint() };
    let when = dish.planned.as_ref().map(|p| {
        let day = short_day(&p.entry.date);
        if p.slot_name.is_empty() { day } else { format!("{day}, {}", p.slot_name) }
    });
    let disabled = !dish.has_ingredients();
    let (name, checked_key) = (dish.name.clone(), key.clone());
    let toggle = move |ev: leptos::ev::Event| {
        let on = event_target_checked(&ev);
        chosen.update(|c| {
            if on {
                c.insert(key.clone(), dish.clone());
            } else {
                c.remove(&key);
            }
        });
    };
    view! {
        <li>
            <label class="pick" class:pick--off=disabled>
                <input type="checkbox" disabled=disabled prop:checked=move || chosen.with(|c| c.contains_key(&checked_key)) on:change=toggle />
                <span class="pick__text">
                    <span>{name}</span>
                    {hint.map(|hint| view! { <span class="pick__hint">{hint}</span> })}
                </span>
                {when.map(|when| view! { <span class="pick__side">{when}</span> })}
            </label>
        </li>
    }
}

#[component]
fn Choose(
    sources: Sources,
    chosen: RwSignal<BTreeMap<String, Dish>>,
    #[prop(into)] on_next: Callback<Vec<Dish>>,
) -> impl IntoView {
    let ctx = use_list();
    let search = RwSignal::new(String::new());
    let sources = StoredValue::new(sources);
    let nothing_there = sources.with_value(|s| s.list.iter().all(|s| s.planned.is_empty() && s.all.is_empty()));

    let planned = sources.with_value(|s| {
        s.list
            .iter()
            .enumerate()
            .filter(|(_, source)| !source.planned.is_empty())
            .map(|(i, source)| {
                let open: Vec<Dish> =
                    ctx.list.with_untracked(|l| source.planned.iter().filter(|d| !l.is_taken(d)).cloned().collect());
                let count = open.len();
                let label = match count {
                    0 => tr("Alles schon übernommen", "Everything already added").to_owned(),
                    1 => tr("Alles Geplante (1 Gericht)", "Everything planned (1 dish)").to_owned(),
                    n => trf!("Alles Geplante ({n} Gerichte)", "Everything planned ({n} dishes)"),
                };
                let rows = source
                    .planned
                    .iter()
                    .map(|dish| {
                        let taken = ctx.list.with_untracked(|l| l.is_taken(dish));
                        view! { <DishRow dish=dish.clone() taken chosen key=dish_key(i, dish) /> }
                    })
                    .collect_view();
                let title = source.title.replacen(tr("Kochen", "Cooking"), tr("Geplant", "Planned"), 1);
                view! {
                    <section>
                        <h3>{title}</h3>
                        <button type="button" class="button button--primary take__all" disabled=count == 0
                            on:click=move |_| on_next.run(open.clone())>{label}</button>
                        <ul class="picks">{rows}</ul>
                    </section>
                }
            })
            .collect_view()
    });
    let all = move || {
        let wanted = search.with(|s| s.trim().to_lowercase());
        sources.with_value(|s| {
            s.list
                .iter()
                .enumerate()
                .filter_map(|(i, source)| {
                    let rows: Vec<_> = source
                        .all
                        .iter()
                        .filter(|d| d.name.to_lowercase().contains(&wanted))
                        .map(|dish| view! { <DishRow dish=dish.clone() taken=false chosen key=dish_key(i, dish) /> })
                        .collect();
                    (!rows.is_empty()).then(|| {
                        view! { <section><h3>{trf!("Alle aus {}", "All from {}", source.title)}</h3><ul class="picks">{rows}</ul></section> }
                    })
                })
                .collect_view()
        })
    };
    let count = move || chosen.with(BTreeMap::len);
    let next = move |_| on_next.run(chosen.with_untracked(|c| c.values().cloned().collect()));

    view! {
        <div class="take__body">
            {sources.with_value(|s| s.problems.iter().map(|p| view! { <p class="banner banner--error">{p.clone()}</p> }).collect_view())}
            {nothing_there.then(|| view! { <p class="muted">{tr("In Kochen und Backen sind noch keine Gerichte oder Rezepte.", "There are no dishes or recipes in Cooking and Baking yet.")}</p> })}
            {planned}
            {(!nothing_there).then(|| view! {
                <input type="search" aria-label=tr("Rezept suchen", "Search recipe") placeholder=tr("Rezept suchen", "Search recipe") prop:value=move || search.get()
                    on:input=move |ev| search.set(event_target_value(&ev)) />
            })}
            {all}
        </div>
        <div class="take__foot">
            <button type="button" class="button button--primary" disabled=move || count() == 0 on:click=next>
                {move || match count() { 0 => tr("Weiter", "Next").to_owned(), n => trf!("Weiter ({n} ausgewählt)", "Next ({n} selected)") }}
            </button>
        </div>
    }
}

#[component]
pub fn TakeDialog(take: Take, #[prop(into)] on_close: Callback<()>) -> impl IntoView {
    let ctx = use_list();
    let step = RwSignal::new(Step::Loading);
    let choosing = take == Take::Choose;
    let sources = StoredValue::new(Sources::default());
    let chosen = RwSignal::new(BTreeMap::<String, Dish>::new());
    spawn_local(async move {
        let today = local_today();
        let sent = match &take {
            Take::Choose => None,
            Take::Sent(sent) => Some(sent),
        };
        let next = match (load(sent, &today).await, sent) {
            (Err(error), _) => Step::Failed(load_problem(&error)),
            (Ok(found), None) => {
                sources.try_set_value(found.clone());
                Step::Choose(found)
            }
            (Ok(found), Some(sent)) => match pick(found, sent) {
                Err(why) => Step::Failed(why),
                Ok(dishes) => {
                    let open = ctx.list.try_with_untracked(|l| dishes.into_iter().filter(|d| !l.is_taken(d)).collect());
                    match open {
                        Some(open) if Vec::is_empty(&open) => Step::Nothing(tr(
                            "Alles Geplante ist schon übernommen.",
                            "Everything planned is already added.",
                        )),
                        Some(open) => Step::Check(open),
                        None => return,
                    }
                }
            },
        };
        step.try_set(next);
    });
    let take_all = move |taken: Taken| {
        ctx.edit(|list| taken.put_on(list));
        on_close.run(());
    };
    let back = choosing.then(|| Callback::new(move |()| step.set(Step::Choose(sources.get_value()))));
    let content = move || {
        match step.get() {
        Step::Loading => {
            view! { <p class="take__body muted" role="status">{tr("Kochen und Backen werden gelesen …", "Reading Cooking and Baking …")}</p> }.into_any()
        }
        Step::Failed(text) => {
            view! { <div class="take__body"><p class="banner banner--error" role="alert">{text}</p></div> }.into_any()
        }
        Step::Nothing(text) => view! { <p class="take__body" role="status">{text}</p> }.into_any(),
        Step::Choose(sources) => {
            view! { <Choose sources chosen on_next=move |dishes| step.set(Step::Check(dishes)) /> }.into_any()
        }
        Step::Check(dishes) => view! { <Check dishes list=ctx.list on_back=back on_take=take_all /> }.into_any(),
    }
    };
    view! {
        <Modal label=tr("Zutaten übernehmen", "Add ingredients") on_close>
            <CloseButton label=tr("Schliessen", "Close") on_close />
            <div class="take">
                <h2>{tr("Zutaten übernehmen", "Add ingredients")}</h2>
                {content}
            </div>
        </Modal>
    }
}
