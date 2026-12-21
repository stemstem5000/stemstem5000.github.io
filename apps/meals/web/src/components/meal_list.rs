//! The repertoire as cards with photo and the start of the recipe; reading and changing happens in a dialog.

use std::collections::{HashMap, HashSet};

use leptos::prelude::*;
use mahlzeiten_core::recipe_text::card_excerpt;
use mahlzeiten_core::{CATEGORIES, Category, Meal, MealStatus, create_meal, meal_statuses};

use super::meal_dialogs::{MealDetail, MealEditor};
use super::parts::{CategoryChips, MealPhoto, PhotoOf, excerpt_or_photos, is_due, nothing_found, status_text};
use super::public_recipes::PublicRecipeList;
use crate::browser::{compare_names, search_text};
use crate::plan_ctx::use_plan;
use crate::public_api::PublicRecipes;

#[derive(Clone, Copy, PartialEq, Eq)]
enum Order {
    List,
    Due,
    Name,
    Category,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Mode {
    View,
    Edit,
}

fn matches(meal: &Meal, query: &str) -> bool {
    let q = search_text(query.trim());
    q.is_empty()
        || [&meal.name, &meal.ingredients, &meal.recipe, &meal.note]
            .into_iter()
            .chain(meal.tags.iter())
            .any(|text| search_text(text).contains(&q))
}

#[component]
fn MealCard(
    id: String,
    statuses: Memo<HashMap<String, MealStatus>>,
    invalid: Memo<HashSet<String>>,
    #[prop(into)] on_open: Callback<()>,
) -> impl IntoView {
    let ctx = use_plan();
    let api = use_context::<PublicRecipes>();
    let meal = {
        let id = id.clone();
        Memo::new(move |_| ctx.plan.with(|p| p.meal(&id).cloned()))
    };
    let status = {
        let id = id.clone();
        Signal::derive(move || statuses.with(|s| s.get(&id).cloned()))
    };
    let is_invalid = {
        let id = id.clone();
        Signal::derive(move || invalid.with(|i| i.contains(&id)))
    };
    let status = move || status.get();
    let is_invalid = move || is_invalid.get();
    let photo = Signal::derive(move || {
        meal.with(|m| {
            m.as_ref().map(PhotoOf::from).unwrap_or(PhotoOf { name: String::new(), photo_id: None, tags: vec![] })
        })
    });
    let flag = move |f: fn(&Meal) -> bool| move || meal.with(|m| m.as_ref().is_some_and(f));
    let body = move || {
        let m = meal.get()?;
        let excerpt = excerpt_or_photos(card_excerpt(&m.ingredients, &m.recipe), m.has_page_photos());
        let author =
            m.source.as_ref().map(|s| api.map_or_else(|| "übernommen".to_owned(), |a| a.author_of(&s.household_id)));
        let tags = (!m.tags.is_empty()).then(|| {
            let tags = m.tags.iter().map(|t| view! { <span class="tag">{t.clone()}</span> }).collect_view();
            view! { <span class="meal-card__tags">{tags}</span> }
        });
        Some(view! {
            <span class="meal-card__name">{if m.name.is_empty() { "Ohne Namen".to_owned() } else { m.name.clone() }}</span>
            <span class="meal-card__meta">
                <span title="Kategorie">{m.shown_category().label()}</span>
                <span title="Wie oft">"↻ " {m.frequency.short()}</span>
                <span title="Aufwand">"⏱ " {m.effort.short()}</span>
                {author.map(|a| view! { <span title="Rezept von">"👤 " {a}</span> })}
            </span>
            {tags}
            {if excerpt.is_empty() {
                view! { <span class="meal-card__recipe meal-card__recipe--empty">"Noch kein Rezept"</span> }.into_any()
            } else {
                view! { <span class="meal-card__recipe">{excerpt}</span> }.into_any()
            }}
        })
    };
    let paused = flag(|m| !m.active);
    let due = { move || meal.with(|m| m.as_ref().is_some_and(|m| m.active)) && is_due(status().as_ref()) };
    view! {
        <li>
            <button type="button" class="meal-card" class:meal-card--paused=paused
                class:meal-card--invalid=is_invalid on:click=move |_| on_open.run(())>
                <MealPhoto of=photo class="meal-card__photo">
                    <span class="meal-card__badges">
                        <Show when=paused><span class="badge">"pausiert"</span></Show>
                        <Show when=due><span class="badge badge--due">"fällig"</span></Show>
                        <Show when=is_invalid><span class="badge badge--invalid">"Eingabe prüfen"</span></Show>
                        <Show when=flag(|m| m.published.is_some())><span class="badge">"öffentlich"</span></Show>
                    </span>
                </MealPhoto>
                <span class="meal-card__body">
                    {body}
                    <span class="meal-card__status">{move || status_text(status().as_ref())}</span>
                </span>
            </button>
        </li>
    }
}

#[component]
pub fn MealList(
    /// Start with the own dishes, to add some.
    own_first: bool,
) -> impl IntoView {
    let ctx = use_plan();
    let api = use_context::<PublicRecipes>();
    let new_name = RwSignal::new(String::new());
    let query = RwSignal::new(String::new());
    let order = RwSignal::new(Order::List);
    let filter = RwSignal::new(None::<Category>);
    let open = RwSignal::new(None::<(String, Mode)>);
    // The published recipes come first; without sharing there are only the own ones.
    let public_view = RwSignal::new(api.is_some() && !own_first);

    let statuses = Memo::new(move |_| ctx.today.with(|today| ctx.plan.with(|p| meal_statuses(p, today))));
    // Meals with invalid input are marked, so they can be found and fixed.
    let invalid = Memo::new(move |_| {
        ctx.validation.with(|v| {
            let issues = v.as_ref().err().map(Vec::as_slice).unwrap_or_default();
            ctx.plan.with(|p| {
                issues
                    .iter()
                    .filter_map(|i| i.path.strip_prefix("meals.")?.split('.').next()?.parse::<usize>().ok())
                    .filter_map(|index| p.meals.get(index).map(|m| m.id.clone()))
                    .collect::<HashSet<_>>()
            })
        })
    });
    let meal_count = move || ctx.plan.with(|p| p.meals.len());
    let sorted_ids = Memo::new(move |_| {
        ctx.plan.with(|p| {
            let mut meals: Vec<&Meal> = p
                .meals
                .iter()
                .filter(|m| filter.get().is_none_or(|c| m.shown_category() == c) && query.with(|q| matches(m, q)))
                .collect();
            match order.get() {
                Order::List => {}
                Order::Name => meals.sort_by(|a, b| compare_names(&a.name, &b.name)),
                Order::Category => {
                    let rank = |m: &Meal| CATEGORIES.iter().position(|c| *c == m.shown_category());
                    meals.sort_by(|a, b| rank(a).cmp(&rank(b)).then_with(|| compare_names(&a.name, &b.name)));
                }
                Order::Due => statuses.with(|s| {
                    let ratio = |m: &Meal| s.get(&m.id).and_then(|s| s.due_ratio).unwrap_or(f64::INFINITY);
                    meals.sort_by(|a, b| ratio(b).total_cmp(&ratio(a)));
                }),
            }
            meals.into_iter().map(|m| m.id.clone()).collect::<Vec<_>>()
        })
    });

    let used_categories = Memo::new(move |_| {
        ctx.plan.with(|p| {
            CATEGORIES.into_iter().filter(|c| p.meals.iter().any(|m| m.shown_category() == *c)).collect::<Vec<_>>()
        })
    });

    let add = move |ev: leptos::ev::SubmitEvent| {
        ev.prevent_default();
        let name = new_name.get_untracked().trim().to_owned();
        if name.is_empty() {
            return;
        }
        let meal = ctx.plan.with_untracked(|p| create_meal(p, &name));
        let id = meal.id.clone();
        ctx.edit(|p| {
            if !p.meals.iter().any(|m| m.id == meal.id) {
                p.meals.push(meal);
            }
        });
        new_name.set(String::new());
        open.set(Some((id, Mode::Edit)));
    };

    let own_list = move || {
        view! {
            <div class="meal-toolbar">
                <form class="add-meal" on:submit=add>
                    <input placeholder="Neues Gericht, z. B. Gemüsesuppe" maxlength="100" aria-label="Neues Gericht"
                        prop:value=move || new_name.get() on:input=move |ev| new_name.set(event_target_value(&ev)) />
                    <button type="submit" class="button button--primary" disabled=move || new_name.with(|n| n.trim().is_empty())>
                        "Hinzufügen"
                    </button>
                </form>
                <Show when=move || { meal_count() > 1 }>
                    <div class="meal-toolbar__filters">
                        <input type="search" placeholder="Suchen" aria-label="Gerichte suchen"
                            prop:value=move || query.get() on:input=move |ev| query.set(event_target_value(&ev)) />
                        <select aria-label="Sortieren" on:change=move |ev| order.set(match event_target_value(&ev).as_str() {
                            "due" => Order::Due,
                            "name" => Order::Name,
                            "category" => Order::Category,
                            _ => Order::List,
                        })>
                            <option value="list" selected=move || order.get() == Order::List>"wie erfasst"</option>
                            <option value="due" selected=move || order.get() == Order::Due>"am längsten her"</option>
                            <option value="name" selected=move || order.get() == Order::Name>"nach Name"</option>
                            <option value="category" selected=move || order.get() == Order::Category>"nach Kategorie"</option>
                        </select>
                    </div>
                </Show>
            </div>
            <CategoryChips used=used_categories filter />
            {move || if meal_count() == 0 {
                view! { <p class="empty">"Noch keine Gerichte. Erfasst oben, was ihr regelmässig oder ab und zu kocht."</p> }.into_any()
            } else if sorted_ids.with(Vec::is_empty) {
                view! { <p class="empty">{nothing_found(&query.get_untracked())}</p> }.into_any()
            } else {
                view! {
                    <ul class="meal-grid">
                        <For each=move || sorted_ids.get() key=|id| id.clone() let:id>
                            <MealCard id=id.clone() statuses invalid on_open=move || {
                                let mode = if invalid.with_untracked(|i| i.contains(&id)) { Mode::Edit } else { Mode::View };
                                open.set(Some((id.clone(), mode)));
                            } />
                        </For>
                    </ul>
                }.into_any()
            }}
        }
    };

    let dialog = move || {
        let (id, mode) = open.get()?;
        if ctx.plan.with_untracked(|p| p.meal(&id).is_none()) {
            return None;
        }
        let status = {
            let id = id.clone();
            Signal::derive(move || statuses.with(|s| s.get(&id).cloned()))
        };
        Some(match mode {
            Mode::View => {
                let edit_id = id.clone();
                view! {
                    <MealDetail id status on_edit=move || open.set(Some((edit_id.clone(), Mode::Edit))) on_close=move || open.set(None) />
                }
                .into_any()
            }
            Mode::Edit => {
                let done_id = id.clone();
                view! {
                    <MealEditor id status
                        on_done=move || {
                            open.set(Some((done_id.clone(), Mode::View)));
                            ctx.step_done();
                            if let Some(api) = api { api.publish_changes(&done_id); }
                        }
                        on_removed=move || { open.set(None); ctx.step_done(); } />
                }
                .into_any()
            }
        })
    };

    let intro = move || {
        if public_view.get() {
            "Was andere Haushalte veröffentlicht haben. Tippe auf ein Rezept, um es zu lesen oder zu übernehmen."
        } else {
            "Euer Repertoire. Tippe auf ein Gericht, um das Rezept zu lesen oder es zu bearbeiten."
        }
    };

    view! {
        <section class="card">
            <div class="card__head">
                <div>
                    <h2>"Gerichte"</h2>
                    <p class="muted">{intro}</p>
                </div>
                {api.map(|_| view! {
                    <div class="tabs tabs--compact" role="tablist" aria-label="Rezepte">
                        <button type="button" role="tab" aria-selected=move || public_view.get().to_string()
                            class="tab" class:tab--active=move || public_view.get() on:click=move |_| public_view.set(true)>"Veröffentlicht"</button>
                        <button type="button" role="tab" aria-selected=move || (!public_view.get()).to_string()
                            class="tab" class:tab--active=move || !public_view.get() on:click=move |_| public_view.set(false)>"Eigene"</button>
                    </div>
                })}
            </div>
            {move || if public_view.get() && api.is_some() {
                view! {
                    <PublicRecipeList on_taken=move |id: String| {
                        public_view.set(false);
                        open.set(Some((id, Mode::View)));
                    } on_edit=move |id: String| open.set(Some((id, Mode::Edit))) />
                }.into_any()
            } else {
                own_list().into_any()
            }}
            {dialog}
        </section>
    }
}
