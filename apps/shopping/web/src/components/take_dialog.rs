//! Taking ingredients over from Kochen and Backen: choose by name, or come
//! with a link from there, then deselect what is in the house. Recipes are
//! read in their own app, here are only their names.

use std::collections::{BTreeMap, HashSet};

use einkaufen_core::{
    Dish, Need, all_meals, all_recipes, needs, planned_dishes, published_meal, published_recipe, short_day, take_over,
};
use leptos::prelude::*;
use leptos::task::spawn_local;
use mahlzeiten_core::MealPlan;
use recipes::shopping_link::ToShopping;
use spaces_core::Error;
use spaces_web::account::{ForeignSpace, read_spaces_of};
use spaces_web::device::load_own_access;
use spaces_web::store::open_data_store_of;
use spaces_web::web_crypto::WebCrypto;

use super::parts::{CloseButton, Modal};
use crate::browser::{local_today, random_id};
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

/// How often a dish is cooked; 0 leaves it out, so it can be taken over later.
const FACTORS: [(f64, &str); 5] = [(0.0, "weglassen"), (0.5, "½×"), (1.0, "1×"), (1.5, "1½×"), (2.0, "2×")];

/// The dishes of one household or book.
#[derive(Clone, PartialEq)]
struct Source {
    title: String,
    /// Only of a household.
    planned: Vec<Dish>,
    all: Vec<Dish>,
}

#[derive(Clone, PartialEq, Default)]
struct Sources {
    list: Vec<Source>,
    problems: Vec<String>,
}

fn problem(app: &str, name: &str, error: &Error) -> String {
    let name = if name.is_empty() { app.to_owned() } else { format!("{app} («{name}»)") };
    format!("{name} lässt sich nicht lesen: {error}")
}

fn collect<D>(
    app: &str,
    spaces: Vec<ForeignSpace<D>>,
    found: &mut Sources,
    read: impl Fn(&str, &D) -> (Vec<Dish>, Vec<Dish>),
) {
    let several = spaces.len() > 1;
    for space in spaces {
        match space.content {
            Ok(document) => {
                let (planned, all) = read(&space.id, &document);
                let title = if several { format!("{app} · {}", space.name) } else { app.to_owned() };
                found.list.push(Source { title, planned, all });
            }
            Err(error) => found.problems.push(problem(app, &space.name, &error)),
        }
    }
}

/// Reads a recipe somebody published. It is not encrypted, but signed.
async fn load_published(app: &str, space: &str, id: &str) -> Result<Option<Dish>, Error> {
    let token = load_own_access().ok_or_else(|| Error::Other("Dafür musst du angemeldet sein.".into()))?;
    if app == "meals" {
        let store = open_data_store_of(&mahlzeiten_core::SPACE_APP, &token);
        let found = mahlzeiten_core::storage::public_recipes::read_recipe(&*store, &WebCrypto, space, id).await?;
        Ok(found.map(|r| published_meal(&r.recipe)))
    } else {
        let store = open_data_store_of(&backen_core::SPACE_APP, &token);
        let found = backen_core::storage::public::read_recipe(&*store, &WebCrypto, space, id).await?;
        Ok(found.map(|r| published_recipe(&r.recipe)))
    }
}

/// Reads what can be chosen, or only the space something was sent from.
async fn load(take: &Take, today: &str) -> Result<Sources, Error> {
    let mut found = Sources::default();
    if let Take::Sent(ToShopping::Published { app, space, id }) = take {
        let all = load_published(app, space, id).await?.into_iter().collect();
        found.list.push(Source { title: String::new(), planned: vec![], all });
        return Ok(found);
    }
    let (app, only) = match take {
        Take::Choose => (None, None),
        Take::Sent(ToShopping::Planned { space }) => (Some("meals"), Some(space.as_str())),
        Take::Sent(ToShopping::Recipe { app, space, .. } | ToShopping::Published { app, space, .. }) => {
            (Some(app.as_str()), Some(space.as_str()))
        }
    };
    if app.is_none_or(|a| a == "meals") {
        let spaces = read_spaces_of::<MealPlan>(&mahlzeiten_core::SPACE_APP, only).await?;
        collect("Kochen", spaces, &mut found, |id, plan| (planned_dishes(plan, id, today), all_meals(plan)));
    }
    if app.is_none_or(|a| a == "baking") {
        let spaces = read_spaces_of::<backen_core::RecipeBook>(&backen_core::SPACE_APP, only).await?;
        collect("Backen", spaces, &mut found, |_, book| (vec![], all_recipes(book)));
    }
    Ok(found)
}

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
    let hint = if taken { Some("schon übernommen") } else { dish.hint() };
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
                    0 => "Alles schon übernommen".to_owned(),
                    1 => "Alles Geplante (1 Gericht)".to_owned(),
                    n => format!("Alles Geplante ({n} Gerichte)"),
                };
                let rows = source
                    .planned
                    .iter()
                    .map(|dish| {
                        let taken = ctx.list.with_untracked(|l| l.is_taken(dish));
                        view! { <DishRow dish=dish.clone() taken chosen key=dish_key(i, dish) /> }
                    })
                    .collect_view();
                let title = source.title.replacen("Kochen", "Geplant", 1);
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
                        view! { <section><h3>{format!("Alle aus {}", source.title)}</h3><ul class="picks">{rows}</ul></section> }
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
            {nothing_there.then(|| view! { <p class="muted">"In Kochen und Backen sind noch keine Gerichte oder Rezepte."</p> })}
            {planned}
            {(!nothing_there).then(|| view! {
                <input type="search" aria-label="Rezept suchen" placeholder="Rezept suchen" prop:value=move || search.get()
                    on:input=move |ev| search.set(event_target_value(&ev)) />
            })}
            {all}
        </div>
        <div class="take__foot">
            <button type="button" class="button button--primary" disabled=move || count() == 0 on:click=next>
                {move || match count() { 0 => "Weiter".to_owned(), n => format!("Weiter ({n} ausgewählt)") }}
            </button>
        </div>
    }
}

/// Everything the dishes need, to deselect what is there.
#[component]
fn Check(dishes: Vec<Dish>, on_back: Option<Callback<()>>, #[prop(into)] on_close: Callback<()>) -> impl IntoView {
    let ctx = use_list();
    let dishes = StoredValue::new(dishes);
    let factors = RwSignal::new(vec![1.0; dishes.with_value(Vec::len)]);
    let scaled = move |factors: Vec<f64>| {
        dishes.with_value(|d| d.iter().cloned().zip(factors).filter(|(_, factor)| *factor > 0.0).collect::<Vec<_>>())
    };
    let needed = Memo::new(move |_| {
        let scaled = scaled(factors.get());
        ctx.list.with(|list| needs(list, &scaled))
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
        ctx.edit_step(|list| take_over(list, &chosen, &scaled, &local_today(), random_id));
        on_close.run(());
    };
    let dish_rows = dishes.with_value(|dishes| {
        dishes
            .iter()
            .enumerate()
            .map(|(i, dish)| {
                let options = FACTORS
                    .into_iter()
                    .map(|(factor, label)| view! { <option value=factor.to_string() selected=factor == 1.0>{label}</option> })
                    .collect_view();
                let when = dish.planned.as_ref().map(|p| short_day(&p.entry.date));
                let hint = [when, dish.hint().map(|h| format!("{h}: bitte selbst eintippen"))]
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
                            <select aria-label=format!("Menge für {}", dish.name) on:change=move |ev| {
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
                    lines.push("steht schon auf der Liste".to_owned());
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
                    <h3>"Zutaten"</h3>
                    <p class="muted">"Nimm weg, was noch da ist."</p>
                    <ul class="picks">{move || rows(false)}</ul>
                </section>
            })}
            {move || has_staples().then(|| view! {
                <section>
                    <h3>"Immer im Haus"</h3>
                    <p class="muted">"Kommt nur auf die Liste, wenn du es ankreuzt."</p>
                    <ul class="picks">{move || rows(true)}</ul>
                </section>
            })}
        </div>
        <div class="take__foot">
            <button type="button" class="button button--primary" disabled=move || count() == 0 on:click=take>
                {move || match count() {
                    1 => "1 Artikel auf die Liste".to_owned(),
                    n => format!("{n} Artikel auf die Liste"),
                }}
            </button>
            {on_back.map(|back| view! {
                <button type="button" class="button button--ghost" on:click=move |_| back.run(())>"Zurück"</button>
            })}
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
        let next = match load(&take, &today).await {
            Err(Error::Offline) => Step::Failed(
                "Ohne Verbindung lassen sich Kochen und Backen nicht lesen. Versuch es später noch einmal.".into(),
            ),
            Err(error) => Step::Failed(error.to_string()),
            Ok(found) => match &take {
                Take::Choose => {
                    sources.try_set_value(found.clone());
                    Step::Choose(found)
                }
                Take::Sent(_) if found.list.is_empty() => Step::Failed(
                    found
                        .problems
                        .first()
                        .cloned()
                        .unwrap_or_else(|| "Das Rezept ist in deinem Konto nicht zu finden.".into()),
                ),
                Take::Sent(ToShopping::Planned { .. }) => {
                    let planned = found.list.into_iter().flat_map(|s| s.planned);
                    let planned: Vec<Dish> = planned.collect();
                    if planned.is_empty() {
                        Step::Nothing("Ab heute ist nichts geplant.")
                    } else {
                        let open =
                            ctx.list.try_with_untracked(|l| planned.into_iter().filter(|d| !l.is_taken(d)).collect());
                        match open {
                            Some(open) if Vec::is_empty(&open) => Step::Nothing("Alles Geplante ist schon übernommen."),
                            Some(open) => Step::Check(open),
                            None => return,
                        }
                    }
                }
                Take::Sent(ToShopping::Recipe { id, .. } | ToShopping::Published { id, .. }) => {
                    match found.list.into_iter().flat_map(|s| s.all).find(|d| d.id == *id) {
                        Some(dish) if dish.has_ingredients() => Step::Check(vec![dish]),
                        Some(_) => Step::Nothing("Das Rezept hat keine Zutaten als Text."),
                        None => Step::Failed("Das Rezept gibt es nicht mehr.".into()),
                    }
                }
            },
        };
        step.try_set(next);
    });
    let back = choosing.then(|| Callback::new(move |()| step.set(Step::Choose(sources.get_value()))));
    let content = move || match step.get() {
        Step::Loading => {
            view! { <p class="take__body muted" role="status">"Kochen und Backen werden gelesen …"</p> }.into_any()
        }
        Step::Failed(text) => {
            view! { <div class="take__body"><p class="banner banner--error" role="alert">{text}</p></div> }.into_any()
        }
        Step::Nothing(text) => view! { <p class="take__body" role="status">{text}</p> }.into_any(),
        Step::Choose(sources) => {
            view! { <Choose sources chosen on_next=move |dishes| step.set(Step::Check(dishes)) /> }.into_any()
        }
        Step::Check(dishes) => view! { <Check dishes on_back=back on_close /> }.into_any(),
    };
    view! {
        <Modal label="Zutaten übernehmen" on_close>
            <CloseButton label="Schliessen" on_close />
            <div class="take">
                <h2>"Zutaten übernehmen"</h2>
                {content}
            </div>
        </Modal>
    }
}
