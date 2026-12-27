//! The repertoire as cards with photo and the start of the recipe; reading and changing happens in a dialog.

use spaces_core::lang::tr;
use std::collections::{HashMap, HashSet};

use leptos::prelude::*;
use mahlzeiten_core::recipe_text::card_excerpt;
use mahlzeiten_core::{CATEGORIES, Category, Meal, MealStatus, create_meal, meal_statuses};
use spaces_web::components::card_size::{CardSizeButton, LargeCards};
use spaces_web::components::info::Info;
use spaces_web::tabs::slide_marker;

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

/// The three lists behind the tabs.
#[derive(Clone, Copy, PartialEq, Eq)]
enum View {
    Public,
    Own,
    /// Those with a star: own ones and linked ones of others.
    Favorites,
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
        let author = m
            .source
            .as_ref()
            .map(|s| api.map_or_else(|| tr("von anderen", "from others").to_owned(), |a| a.author_of(&s.household_id)));
        let tags = (!m.tags.is_empty()).then(|| {
            let tags = m.tags.iter().map(|t| view! { <span class="tag">{t.clone()}</span> }).collect_view();
            view! { <span class="meal-card__tags">{tags}</span> }
        });
        Some(view! {
            <span class="meal-card__name">{if m.name.is_empty() { tr("Ohne Namen", "No name").to_owned() } else { m.name.clone() }}</span>
            <span class="meal-card__meta">
                <span title=tr("Kategorie", "Category")>{m.shown_category().label()}</span>
                <span title=tr("Wie oft", "How often")>"↻ " {m.frequency.short()}</span>
                <span title=tr("Aufwand", "Effort")>"⏱ " {m.effort.short()}</span>
                {author.map(|a| view! { <span title=tr("Rezept von", "Recipe from")>"👤 " {a}</span> })}
            </span>
            {tags}
            {if excerpt.is_empty() {
                view! { <span class="meal-card__recipe meal-card__recipe--empty">{tr("Noch kein Rezept", "No recipe yet")}</span> }.into_any()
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
                        <Show when=flag(Meal::is_favorite)><span class="badge badge--favorite" title=tr("Favorit", "Favourite")>"★"</span></Show>
                        <Show when=paused><span class="badge">{tr("pausiert", "paused")}</span></Show>
                        <Show when=due><span class="badge badge--due">{tr("fällig", "due")}</span></Show>
                        <Show when=is_invalid><span class="badge badge--invalid">{tr("Eingabe prüfen", "Check entry")}</span></Show>
                        <Show when=flag(|m| m.published.is_some())><span class="badge">{tr("öffentlich", "public")}</span></Show>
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
    let shown = RwSignal::new(if api.is_some() && !own_first { View::Public } else { View::Own });
    let large = LargeCards::provide();
    let view_row = NodeRef::<leptos::html::Div>::new();
    slide_marker(move || view_row.get().map(Into::into), move || shown.track());
    // Search and category belong to one list; the next one starts with everything.
    let show = move |view: View| {
        if shown.get_untracked() != view {
            query.set(String::new());
            filter.set(None);
            shown.set(view);
        }
    };
    let in_view = move |m: &Meal| match shown.get() {
        View::Favorites => m.is_favorite(),
        // Linked recipes are only here through their star.
        _ => m.source.is_none(),
    };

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
    let meal_count = move || ctx.plan.with(|p| p.meals.iter().filter(|m| in_view(m)).count());
    let sorted_ids = Memo::new(move |_| {
        ctx.plan.with(|p| {
            let mut meals: Vec<&Meal> = p
                .meals
                .iter()
                .filter(|m| {
                    in_view(m) && filter.get().is_none_or(|c| m.shown_category() == c) && query.with(|q| matches(m, q))
                })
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
            CATEGORIES
                .into_iter()
                .filter(|c| p.meals.iter().any(|m| in_view(m) && m.shown_category() == *c))
                .collect::<Vec<_>>()
        })
    });

    let add = move |ev: leptos::ev::SubmitEvent| {
        ev.prevent_default();
        let name = new_name.get_untracked().trim().to_owned();
        if name.is_empty() {
            return;
        }
        let meal = create_meal(&name);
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
                <Show when=move || shown.get() != View::Favorites>
                    <form class="add-meal" on:submit=add>
                        <input placeholder=tr("Neues Gericht, z. B. Gemüsesuppe", "New dish, e.g. vegetable soup") maxlength="100" aria-label=tr("Neues Gericht", "New dish")
                            prop:value=move || new_name.get() on:input=move |ev| new_name.set(event_target_value(&ev)) />
                        <button type="submit" class="button button--primary" disabled=move || new_name.with(|n| n.trim().is_empty())>
                            {tr("Hinzufügen", "Add")}
                        </button>
                    </form>
                </Show>
                <Show when=move || { meal_count() > 1 }>
                    <div class="meal-toolbar__filters">
                        <input type="search" placeholder=tr("Suchen", "Search") aria-label=tr("Gerichte suchen", "Search dishes")
                            prop:value=move || query.get() on:input=move |ev| query.set(event_target_value(&ev)) />
                        <select aria-label=tr("Sortieren", "Sort") on:change=move |ev| order.set(match event_target_value(&ev).as_str() {
                            "due" => Order::Due,
                            "name" => Order::Name,
                            "category" => Order::Category,
                            _ => Order::List,
                        })>
                            <option value="list" selected=move || order.get() == Order::List>{tr("wie erfasst", "as entered")}</option>
                            <option value="due" selected=move || order.get() == Order::Due>{tr("am längsten her", "longest ago")}</option>
                            <option value="name" selected=move || order.get() == Order::Name>{tr("nach Name", "by name")}</option>
                            <option value="category" selected=move || order.get() == Order::Category>{tr("nach Kategorie", "by category")}</option>
                        </select>
                        <CardSizeButton />
                    </div>
                </Show>
            </div>
            <CategoryChips used=used_categories filter />
            {move || if meal_count() == 0 && shown.get() == View::Favorites {
                view! { <p class="empty">{tr("Noch keine Favoriten. Öffne ein Rezept unter «Veröffentlicht» oder «Eigene» und tippe auf den Stern ☆.", "No favourites yet. Open a recipe under “Published” or “Own” and tap the star ☆.")}</p> }.into_any()
            } else if meal_count() == 0 {
                view! { <p class="empty">{tr("Noch keine Gerichte. Erfasst oben, was ihr regelmässig oder ab und zu kocht.", "No dishes yet. Enter above what you cook regularly or now and then.")}</p> }.into_any()
            } else if sorted_ids.with(Vec::is_empty) {
                view! { <p class="empty">{nothing_found(&query.get_untracked())}</p> }.into_any()
            } else {
                view! {
                    <ul class="meal-grid" class:meal-grid--large=move || large.get()>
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
                            if let Some(api) = api { api.publish_changes(&done_id); }
                        }
                        on_removed=move || { open.set(None) } />
                }
                .into_any()
            }
        })
    };

    let intro = move || match shown.get() {
        View::Public => tr(
            "Was andere Haushalte veröffentlicht haben. Tippe auf ein Rezept, um es zu lesen, zu kopieren oder mit dem Stern zu den Favoriten zu nehmen. Ändern kann ein Rezept nur der Haushalt, der es veröffentlicht hat.",
            "What other households have published. Tap a recipe to read it, copy it or add it to your favourites with the star. Only the household that published a recipe can change it.",
        ),
        View::Own => tr(
            "Euer Repertoire. Tippe auf ein Gericht, um das Rezept zu lesen oder es zu bearbeiten.",
            "Your repertoire. Tap a dish to read the recipe or edit it.",
        ),
        View::Favorites => tr(
            "Was ihr am liebsten kocht, eigene Gerichte und solche von anderen. Der Plan schlägt sie vor.",
            "What you like to cook most, your own dishes and those of others. The plan suggests them.",
        ),
    };

    view! {
        <section class="card">
            <div class="card__head">
                <h2>{tr("Gerichte", "Dishes")} <Info about=tr("Gerichte", "Dishes")>{intro}</Info></h2>
                <div class="tabs tabs--compact" role="tablist" aria-label=tr("Rezepte", "Recipes") node_ref=view_row>
                    {[(View::Public, tr("Veröffentlicht", "Published")), (View::Own, tr("Eigene", "Own")), (View::Favorites, tr("★ Favoriten", "★ Favourites"))]
                        .into_iter()
                        .filter(|(v, _)| *v != View::Public || api.is_some())
                        .map(|(v, label)| view! {
                            <button type="button" role="tab" aria-selected=move || (shown.get() == v).to_string()
                                class="tab" class:tab--active=move || shown.get() == v on:click=move |_| show(v)>{label}</button>
                        })
                        .collect_view()}
                </div>
            </div>
            {move || if shown.get() == View::Public {
                view! {
                    <PublicRecipeList on_taken=move |id: String| {
                        show(View::Own);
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
