//! The last step before ingredients go on the list: how much of each dish, and
//! what is in the house already.

use spaces_core::lang::tr;
use spaces_core::trf;
use std::collections::HashSet;

use einkaufen_core::{Dish, Need, ShoppingList, needs, short_day, take_over};
use leptos::prelude::*;

use crate::parts::{local_today, random_id};

/// How often a dish is cooked; 0 leaves it out, so it can be taken over later.
fn factor_choices() -> [(f64, &'static str); 5] {
    [(0.0, tr("weglassen", "leave out")), (0.5, "½×"), (1.0, "1×"), (1.5, "1½×"), (2.0, "2×")]
}

/// What was chosen for the list.
#[derive(Clone)]
pub struct Taken {
    needs: Vec<Need>,
    /// Each with how often it is cooked.
    dishes: Vec<(Dish, f64)>,
}

impl Taken {
    /// How many articles these are.
    pub fn count(&self) -> usize {
        self.needs.len()
    }

    pub fn put_on(&self, list: &mut ShoppingList) {
        take_over(list, &self.needs, &self.dishes, &local_today(), random_id);
    }
}

/// Everything the dishes need, to deselect what is there.
#[component]
pub fn Check(
    dishes: Vec<Dish>,
    /// The list they are for: what is on it already, and what is always in the house.
    #[prop(into)]
    list: Signal<ShoppingList>,
    #[prop(optional_no_strip)] on_back: Option<Callback<()>>,
    /// While they are being put on the list.
    #[prop(optional, into)]
    busy: Signal<bool>,
    #[prop(into)] on_take: Callback<Taken>,
) -> impl IntoView {
    let dishes = StoredValue::new(dishes);
    let factors = RwSignal::new(vec![1.0; dishes.with_value(Vec::len)]);
    let scaled = move |factors: Vec<f64>| {
        dishes.with_value(|d| d.iter().cloned().zip(factors).filter(|(_, factor)| *factor > 0.0).collect::<Vec<_>>())
    };
    let needed = Memo::new(move |_| {
        let scaled = scaled(factors.get());
        list.with(|list| needs(list, &scaled))
    });
    // Keys whose tick differs from the start: another factor keeps them.
    let changed = RwSignal::new(HashSet::<String>::new());
    let is_chosen = move |need: &Need| need.staple == changed.with(|c| c.contains(&need.key));
    let count = move || needed.with(|n| n.iter().filter(|n| is_chosen(n)).count());

    let take = move |_| {
        let chosen: Vec<Need> = needed.with_untracked(|n| {
            let changed = changed.get_untracked();
            n.iter().filter(|n| n.staple == changed.contains(&n.key)).cloned().collect()
        });
        let scaled = scaled(factors.get_untracked());
        on_take.run(Taken { needs: chosen, dishes: scaled });
    };
    let dish_rows = dishes.with_value(|dishes| {
        dishes
            .iter()
            .enumerate()
            .map(|(i, dish)| {
                let options = factor_choices()
                    .into_iter()
                    .map(|(factor, label)| view! { <option value=factor.to_string() selected=factor == 1.0>{label}</option> })
                    .collect_view();
                let when = dish.planned.as_ref().map(|p| short_day(&p.entry.date));
                let hint = [when, dish.hint().map(|h| trf!("{h}: bitte selbst eintippen", "{h}: please type them in yourself"))]
                    .into_iter()
                    .flatten()
                    .collect::<Vec<_>>()
                    .join(" · ");
                view! {
                    <li class="pick">
                        <span class="pick__text">
                            <span>{dish.name.clone()}</span>
                            {(!hint.is_empty()).then(|| view! { <span class="pick__hint">{hint}</span> })}
                        </span>
                        {dish.has_ingredients().then(|| view! {
                            <select aria-label=trf!("Menge für {}", "Amount for {}", dish.name) on:change=move |ev| {
                                let factor = event_target_value(&ev).parse().unwrap_or(1.0);
                                factors.update(|f| f[i] = factor);
                            }>{options}</select>
                        })}
                    </li>
                }
            })
            .collect_view()
    });
    let rows = move |staple: bool| {
        needed
            .get()
            .into_iter()
            .filter(|n| n.staple == staple)
            .map(|need| {
                let checked = is_chosen(&need);
                let mut lines: Vec<String> = vec![];
                for (_, origin) in &need.parts {
                    if !lines.contains(&origin.dish) {
                        lines.push(origin.dish.clone());
                    }
                }
                if need.on_list {
                    lines.push(tr("steht schon auf der Liste", "already on the list").to_owned());
                }
                let key = need.key.clone();
                view! {
                    <li>
                        <label class="pick">
                            <input type="checkbox" prop:checked=checked on:change=move |_| changed.update(|c| {
                                if !c.remove(&key) {
                                    c.insert(key.clone());
                                }
                            }) />
                            <span class="pick__text">
                                <span>{need.name}</span>
                                <span class="pick__hint">{lines.join(" · ")}</span>
                            </span>
                            <span class="pick__side">{need.quantity}</span>
                        </label>
                    </li>
                }
            })
            .collect_view()
    };
    let has_staples = move || needed.with(|n| n.iter().any(|n| n.staple));
    let has_others = move || needed.with(|n| n.iter().any(|n| !n.staple));
    view! {
        <div class="take__body">
            <section><ul class="picks">{dish_rows}</ul></section>
            {move || has_others().then(|| view! {
                <section>
                    <h3>{tr("Zutaten", "Ingredients")}</h3>
                    <p class="muted">{tr("Nimm weg, was noch da ist.", "Untick what you still have.")}</p>
                    <ul class="picks">{move || rows(false)}</ul>
                </section>
            })}
            {move || has_staples().then(|| view! {
                <section>
                    <h3>{tr("Immer im Haus", "Always at home")}</h3>
                    <p class="muted">{tr("Kommt nur auf die Liste, wenn du es ankreuzt.", "Only goes on the list if you tick it.")}</p>
                    <ul class="picks">{move || rows(true)}</ul>
                </section>
            })}
        </div>
        <div class="take__foot">
            <button type="button" class="button button--primary" disabled=move || busy.get() || count() == 0 on:click=take>
                {move || match count() {
                    _ if busy.get() => tr("Wird eingetragen …", "Adding …").to_owned(),
                    1 => tr("1 Artikel auf die Liste", "Add 1 item to the list").to_owned(),
                    n => trf!("{n} Artikel auf die Liste", "Add {n} items to the list"),
                }}
            </button>
            {on_back.map(|back| view! {
                <button type="button" class="button button--ghost" on:click=move |_| back.run(())>{tr("Zurück", "Back")}</button>
            })}
        </div>
    }
}
