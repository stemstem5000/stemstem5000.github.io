//! The recipes as cards with photo and the start of the recipe; reading and
//! changing happens in a dialog. Filter by category and text; the favourites have their own tab.

use std::collections::HashSet;

use backen_core::recipe_text::card_excerpt;
use backen_core::{CATEGORIES, Category, Recipe, create_recipe};
use leptos::prelude::*;
use spaces_web::components::card_size::{CardSizeButton, LargeCards};
use spaces_web::components::info::Info;
use spaces_web::tabs::slide_marker;

use super::parts::{RecipePhoto, baked_text, excerpt_or_photos};
use super::public_recipes::PublicRecipeList;
use super::recipe_dialogs::{RecipeDetail, RecipeEditor};
use crate::book_ctx::use_book;
use crate::browser::{compare_names, search_text};
use crate::public_api::PublicRecipes;

#[derive(Clone, Copy, PartialEq, Eq)]
enum Order {
    Name,
    Added,
    Baked,
    Category,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Mode {
    View,
    Edit,
}

/// The three lists behind the tabs.
#[derive(Clone, Copy, PartialEq, Eq)]
enum View {
    Public,
    Own,
    /// Those with a star: own ones and linked ones of others.
    Favorites,
}

/// Which recipes are shown: all or one category.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Filter {
    All,
    Category(Category),
}

fn matches(recipe: &Recipe, query: &str, filter: Filter) -> bool {
    let fits = match filter {
        Filter::All => true,
        Filter::Category(category) => recipe.category == category,
    };
    let q = search_text(query.trim());
    fits && (q.is_empty()
        || [&recipe.name, &recipe.ingredients, &recipe.recipe, &recipe.note, &recipe.yields]
            .into_iter()
            .chain(recipe.tags.iter())
            .any(|text| search_text(text).contains(&q)))
}

/// Filter buttons, only for the categories that occur (`used`).
#[component]
pub fn FilterChips(used: Memo<Vec<Category>>, filter: RwSignal<Filter>) -> impl IntoView {
    let chip = move |value: Filter, label: String| {
        view! {
            <button type="button" class="chip" class:chip--active=move || filter.get() == value
                aria-pressed=move || (filter.get() == value).to_string()
                on:click=move |_| filter.set(if filter.get_untracked() == value { Filter::All } else { value })>
                {label}
            </button>
        }
    };
    move || {
        let (used, current) = (used.get(), filter.get());
        // The chosen one stays, so it can be switched off even if its last recipe is gone.
        let categories: Vec<Category> =
            CATEGORIES.into_iter().filter(|c| used.contains(c) || current == Filter::Category(*c)).collect();
        (categories.len() > 1 || current != Filter::All).then(|| {
            view! {
                <div class="chips" role="group" aria-label="Kategorie">
                    {chip(Filter::All, "Alle".to_owned())}
                    {categories.into_iter().map(|c| chip(Filter::Category(c), format!("{} {}", c.emoji(), c.label()))).collect_view()}
                </div>
            }
        })
    }
}

/// What to say when search and filter leave nothing.
pub fn nothing_found(query: &str) -> String {
    let query = query.trim();
    if query.is_empty() {
        "Kein Rezept in dieser Auswahl.".to_owned()
    } else {
        format!("Kein Rezept passt zu «{query}».")
    }
}

#[component]
fn RecipeCard(id: String, invalid: Memo<HashSet<String>>, #[prop(into)] on_open: Callback<()>) -> impl IntoView {
    let ctx = use_book();
    let api = use_context::<PublicRecipes>();
    let recipe = {
        let id = id.clone();
        Memo::new(move |_| ctx.book.with(|b| b.recipe(&id).cloned()))
    };
    let is_invalid = {
        let id = id.clone();
        Signal::derive(move || invalid.with(|i| i.contains(&id)))
    };
    let photo = Signal::derive(move || recipe.get());
    let favorite = move || recipe.with(|r| r.as_ref().is_some_and(Recipe::is_favorite));
    let body = move || {
        let r = recipe.get()?;
        let excerpt = excerpt_or_photos(card_excerpt(&r.ingredients, &r.recipe), r.has_page_photos());
        let tags = (!r.tags.is_empty()).then(|| {
            let tags = r.tags.iter().map(|t| view! { <span class="tag">{t.clone()}</span> }).collect_view();
            view! { <span class="meal-card__tags">{tags}</span> }
        });
        let yields = r.yields.trim().to_owned();
        let oven = r.oven.trim().to_owned();
        let author =
            r.source.as_ref().map(|s| api.map_or_else(|| "von anderen".to_owned(), |a| a.author_of(&s.space_id)));
        Some(view! {
            <span class="meal-card__name">{if r.name.trim().is_empty() { "Ohne Namen".to_owned() } else { r.name.clone() }}</span>
            <span class="meal-card__meta">
                <span title="Kategorie">{r.category.label()}</span>
                {(!yields.is_empty()).then(|| view! { <span title="Menge / Form">"◯ " {yields}</span> })}
                {(!oven.is_empty()).then(|| view! { <span title="Backen">"🔥 " {oven}</span> })}
                {author.map(|a| view! { <span title="Rezept aus">"📖 " {a}</span> })}
            </span>
            {tags}
            {if excerpt.is_empty() {
                view! { <span class="meal-card__recipe meal-card__recipe--empty">"Noch kein Rezept"</span> }.into_any()
            } else {
                view! { <span class="meal-card__recipe">{excerpt}</span> }.into_any()
            }}
            <span class="meal-card__status">{ctx.today.with(|today| baked_text(&r, today))}</span>
        })
    };
    view! {
        <li>
            <button type="button" class="meal-card" class:meal-card--invalid=move || is_invalid.get()
                on:click=move |_| on_open.run(())>
                <RecipePhoto of=photo class="meal-card__photo">
                    <span class="meal-card__badges">
                        <Show when=favorite><span class="badge badge--favorite" title="Favorit">"★"</span></Show>
                        <Show when=move || is_invalid.get()><span class="badge badge--invalid">"Eingabe prüfen"</span></Show>
                        <Show when=move || recipe.with(|r| r.as_ref().is_some_and(|r| r.published.is_some()))>
                            <span class="badge">"öffentlich"</span>
                        </Show>
                    </span>
                </RecipePhoto>
                <span class="meal-card__body">{body}</span>
            </button>
        </li>
    }
}

#[component]
pub fn RecipeList() -> impl IntoView {
    let ctx = use_book();
    let api = use_context::<PublicRecipes>();
    // The published recipes come first; without sharing there are only the own ones.
    let shown = RwSignal::new(if api.is_some() { View::Public } else { View::Own });
    let large = LargeCards::provide();
    let view_row = NodeRef::<leptos::html::Div>::new();
    slide_marker(move || view_row.get().map(Into::into), move || shown.track());
    let new_name = RwSignal::new(String::new());
    let new_category = RwSignal::new(Category::Cake);
    let query = RwSignal::new(String::new());
    let order = RwSignal::new(Order::Name);
    let filter = RwSignal::new(Filter::All);
    let open = RwSignal::new(None::<(String, Mode)>);
    // Search and category belong to one list; the next one starts with everything.
    let show = move |view: View| {
        if shown.get_untracked() != view {
            query.set(String::new());
            filter.set(Filter::All);
            shown.set(view);
        }
    };
    let in_view = move |r: &Recipe| match shown.get() {
        View::Favorites => r.is_favorite(),
        // Linked recipes are only here through their star.
        _ => r.source.is_none(),
    };

    // Recipes with invalid input are marked, so they can be found and fixed.
    let invalid = Memo::new(move |_| {
        ctx.validation.with(|v| {
            let issues = v.as_ref().err().map(Vec::as_slice).unwrap_or_default();
            ctx.book.with(|b| {
                issues
                    .iter()
                    .filter_map(|i| i.path.strip_prefix("recipes.")?.split('.').next()?.parse::<usize>().ok())
                    .filter_map(|index| b.recipes.get(index).map(|r| r.id.clone()))
                    .collect::<HashSet<_>>()
            })
        })
    });
    let count = move || ctx.book.with(|b| b.recipes.iter().filter(|r| in_view(r)).count());
    let sorted_ids = Memo::new(move |_| {
        ctx.book.with(|b| {
            let current = filter.get();
            let mut recipes: Vec<&Recipe> =
                b.recipes.iter().filter(|r| in_view(r) && query.with(|q| matches(r, q, current))).collect();
            match order.get() {
                Order::Added => {}
                Order::Name => recipes.sort_by(|a, b| compare_names(&a.name, &b.name)),
                Order::Category => {
                    let rank = |r: &Recipe| CATEGORIES.iter().position(|c| *c == r.category);
                    recipes.sort_by(|a, b| rank(a).cmp(&rank(b)).then_with(|| compare_names(&a.name, &b.name)));
                }
                // Never baked last; the most recent first.
                Order::Baked => recipes.sort_by(|a, b| b.last_baked.cmp(&a.last_baked)),
            }
            recipes.into_iter().map(|r| r.id.clone()).collect::<Vec<_>>()
        })
    });
    // Only the categories that have recipes get a filter button.
    let used_categories = Memo::new(move |_| {
        ctx.book.with(|b| {
            CATEGORIES
                .into_iter()
                .filter(|c| b.recipes.iter().any(|r| in_view(r) && r.category == *c))
                .collect::<Vec<_>>()
        })
    });

    let add = move |ev: leptos::ev::SubmitEvent| {
        ev.prevent_default();
        let name = new_name.get_untracked().trim().to_owned();
        if name.is_empty() {
            return;
        }
        let recipe = ctx.book.with_untracked(|b| create_recipe(b, &name, new_category.get_untracked()));
        let id = recipe.id.clone();
        ctx.edit(|b| {
            if !b.recipes.iter().any(|r| r.id == recipe.id) {
                b.recipes.push(recipe);
            }
        });
        new_name.set(String::new());
        open.set(Some((id, Mode::Edit)));
    };

    let category_options = move || {
        CATEGORIES
            .into_iter()
            .map(|c| view! { <option value=c.key() selected=move || new_category.get() == c>{c.label()}</option> })
            .collect_view()
    };

    let dialog = move || {
        let (id, mode) = open.get()?;
        if ctx.book.with_untracked(|b| b.recipe(&id).is_none()) {
            return None;
        }
        Some(match mode {
            Mode::View => {
                let edit_id = id.clone();
                view! {
                    <RecipeDetail id on_edit=move || open.set(Some((edit_id.clone(), Mode::Edit))) on_close=move || open.set(None) />
                }
                .into_any()
            }
            Mode::Edit => {
                let done_id = id.clone();
                view! {
                    <RecipeEditor id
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

    let own_list = move || {
        view! {
            <div class="meal-toolbar">
                <Show when=move || shown.get() != View::Favorites>
                    <form class="add-meal" on:submit=add>
                        <input placeholder="Neues Rezept, z. B. Schoggikuchen" maxlength="100" aria-label="Neues Rezept"
                            prop:value=move || new_name.get() on:input=move |ev| new_name.set(event_target_value(&ev)) />
                        <select aria-label="Kategorie" on:change=move |ev| {
                            if let Some(c) = Category::from_key(&event_target_value(&ev)) { new_category.set(c); }
                        }>{category_options}</select>
                        <button type="submit" class="button button--primary" disabled=move || new_name.with(|n| n.trim().is_empty())>
                            "Hinzufügen"
                        </button>
                    </form>
                </Show>
                <Show when=move || { count() > 1 }>
                    <div class="meal-toolbar__filters">
                        <input type="search" placeholder="Suchen" aria-label="Rezepte suchen"
                            prop:value=move || query.get() on:input=move |ev| query.set(event_target_value(&ev)) />
                        <select aria-label="Sortieren" on:change=move |ev| order.set(match event_target_value(&ev).as_str() {
                            "added" => Order::Added,
                            "baked" => Order::Baked,
                            "category" => Order::Category,
                            _ => Order::Name,
                        })>
                            <option value="name" selected=move || order.get() == Order::Name>"nach Name"</option>
                            <option value="category" selected=move || order.get() == Order::Category>"nach Kategorie"</option>
                            <option value="added" selected=move || order.get() == Order::Added>"wie erfasst"</option>
                            <option value="baked" selected=move || order.get() == Order::Baked>"zuletzt gebacken"</option>
                        </select>
                        <CardSizeButton />
                    </div>
                </Show>
            </div>
            <FilterChips used=used_categories filter />
            {move || if count() == 0 && shown.get() == View::Favorites {
                view! { <p class="empty">"Noch keine Favoriten. Öffne ein Rezept unter «Veröffentlicht» oder «Eigene» und tippe auf den Stern ☆."</p> }.into_any()
            } else if count() == 0 {
                view! { <p class="empty">"Noch keine Rezepte. Erfasst oben eure Lieblingsrezepte – vom Zopf bis zur Geburtstagstorte."</p> }.into_any()
            } else if sorted_ids.with(Vec::is_empty) {
                view! { <p class="empty">{nothing_found(&query.get_untracked())}</p> }.into_any()
            } else {
                view! {
                    <ul class="meal-grid" class:meal-grid--large=move || large.get()>
                        <For each=move || sorted_ids.get() key=|id| id.clone() let:id>
                            <RecipeCard id=id.clone() invalid on_open=move || {
                                let mode = if invalid.with_untracked(|i| i.contains(&id)) { Mode::Edit } else { Mode::View };
                                open.set(Some((id.clone(), mode)));
                            } />
                        </For>
                    </ul>
                }.into_any()
            }}
        }
    };
    let intro = move || match shown.get() {
        View::Public => {
            "Was andere veröffentlicht haben. Tippe auf ein Rezept, um es zu lesen, zu kopieren oder mit dem Stern zu den Favoriten zu nehmen. Ändern kann ein Rezept nur das Rezeptbuch, aus dem es stammt."
        }
        View::Own => "Eure Backrezepte. Tippe auf ein Rezept, um es zu lesen oder zu bearbeiten.",
        View::Favorites => "Was ihr am liebsten backt, eigene Rezepte und solche von anderen.",
    };

    view! {
        <section class="card">
            <div class="card__head">
                <h2>"Rezepte" <Info about="Rezepte">{intro}</Info></h2>
                <div class="tabs tabs--compact" role="tablist" aria-label="Rezepte" node_ref=view_row>
                    {[(View::Public, "Veröffentlicht"), (View::Own, "Eigene"), (View::Favorites, "★ Favoriten")]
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
