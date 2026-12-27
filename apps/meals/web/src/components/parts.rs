//! Small building blocks: dialog, meal photo, recipe text.

use leptos::html;
use leptos::prelude::*;
use mahlzeiten_core::dish_emoji::{dish_emoji, placeholder_hue};
use mahlzeiten_core::format::{format_ago, format_day};
use mahlzeiten_core::recipe_text::{
    IngredientKind, PreparationBlock, TextPart, ingredient_lines, linked_text, preparation_blocks,
};
use mahlzeiten_core::{CATEGORIES, Category, Meal, MealPlan, MealStatus};
use spaces_core::lang::tr;
use spaces_core::trf;
use wasm_bindgen::JsCast;

pub use recipe_web::page_photos::CloseButton;
use recipe_web::page_photos::PagePhotos;
use recipe_web::photos::{PhotoContext, PhotoState, photo_state};

/// «zuletzt vor 3 Tagen · geplant Fr 18.12.»
pub fn status_text(status: Option<&MealStatus>) -> String {
    let Some(status) = status else { return String::new() };
    let mut parts = vec![status.days_since.map_or_else(
        || tr("noch nie gegessen", "never eaten yet").to_owned(),
        |d| trf!("zuletzt {}", "last {}", format_ago(d)),
    )];
    if let Some(next) = &status.next_planned {
        parts.push(trf!("geplant {}", "planned {}", format_day(next)));
    }
    parts.join(" · ")
}

pub fn is_due(status: Option<&MealStatus>) -> bool {
    status.is_some_and(MealStatus::is_due)
}

/// The slots a meal fits, by name.
pub fn slot_names(plan: &MealPlan, meal: &Meal) -> String {
    let slots = plan.settings.slots.iter();
    let names: Vec<&str> = if meal.slot_ids.is_empty() {
        slots.map(|s| s.shown_name()).collect()
    } else {
        slots.filter(|s| meal.slot_ids.contains(&s.id)).map(|s| s.shown_name()).collect()
    };
    names.join(", ")
}

/// Buttons to show one category only; `used` are those that occur in the list.
#[component]
pub fn CategoryChips(used: Memo<Vec<Category>>, filter: RwSignal<Option<Category>>) -> impl IntoView {
    let chip = move |value: Option<Category>, label: String| {
        view! {
            <button type="button" class="chip" class:chip--active=move || filter.get() == value
                aria-pressed=move || (filter.get() == value).to_string()
                on:click=move |_| filter.set(if filter.get_untracked() == value { None } else { value })>
                {label}
            </button>
        }
    };
    move || {
        let used = used.get();
        // The chosen one stays, so it can be switched off even if its last recipe is gone.
        let shown: Vec<Category> =
            CATEGORIES.into_iter().filter(|c| used.contains(c) || filter.get() == Some(*c)).collect();
        (shown.len() > 1 || filter.get().is_some()).then(|| {
            view! {
                <div class="chips" role="group" aria-label=tr("Kategorie", "Category")>
                    {chip(None, tr("Alle", "All").to_owned())}
                    {shown.into_iter().map(|c| chip(Some(c), format!("{} {}", c.emoji(), c.label()))).collect_view()}
                </div>
            }
        })
    }
}

/// What to say when search and filter leave nothing.
pub fn nothing_found(query: &str) -> String {
    let query = query.trim();
    if query.is_empty() {
        tr("Kein Rezept in dieser Auswahl.", "No recipe in this selection.").to_owned()
    } else {
        trf!("Kein Rezept passt zu «{query}».", "No recipe matches “{query}”.")
    }
}

/// A modal dialog: Escape or a click beside it closes it.
#[component]
pub fn Modal(#[prop(into)] label: String, #[prop(into)] on_close: Callback<()>, children: Children) -> impl IntoView {
    let dialog = NodeRef::<html::Dialog>::new();
    Effect::new(move |_| {
        if let Some(dialog) = dialog.get()
            && !dialog.open()
        {
            let _ = dialog.show_modal();
            // Not the first button, which would show a focus ring.
            let _ = dialog.focus();
        }
    });
    view! {
        <dialog node_ref=dialog class="modal" tabindex="-1" aria-label=label
            on:cancel=move |ev: web_sys::Event| { ev.prevent_default(); on_close.run(()); }
            on:click=move |ev| {
                let target = ev.target().and_then(|t| t.dyn_into::<web_sys::Element>().ok());
                if target.is_some_and(|t| t.class_list().contains("modal")) { on_close.run(()); }
            }>
            <div class="modal__content">{children()}</div>
        </dialog>
    }
}

/// What a photo needs to know about its meal or recipe.
#[derive(Clone, Debug, PartialEq)]
pub struct PhotoOf {
    pub name: String,
    pub photo_id: Option<String>,
    pub tags: Vec<String>,
}

impl From<&Meal> for PhotoOf {
    fn from(meal: &Meal) -> Self {
        PhotoOf { name: meal.name.clone(), photo_id: meal.photo_id.clone(), tags: meal.tags.clone() }
    }
}

impl From<&mahlzeiten_core::SharedRecipe> for PhotoOf {
    fn from(recipe: &mahlzeiten_core::SharedRecipe) -> Self {
        PhotoOf { name: recipe.name.clone(), photo_id: recipe.photo_id.clone(), tags: recipe.tags.clone() }
    }
}

/// The photo of a dish, or a coloured placeholder with a symbol or its first letter.
#[component]
pub fn MealPhoto(
    #[prop(into)] of: Signal<PhotoOf>,
    class: &'static str,
    #[prop(optional)] children: Option<Children>,
) -> impl IntoView {
    let source = expect_context::<PhotoContext>();
    let state = move || {
        of.with(|m| m.photo_id.clone()).map_or(PhotoState::None, |id| photo_state(&id, source.get_value()).get())
    };
    let style = move || match state() {
        PhotoState::Ready(_) => String::new(),
        _ => {
            let hue = of.with(|m| placeholder_hue(&m.name));
            format!("background: linear-gradient(135deg, hsl({hue} 55% 82%), hsl({} 60% 70%))", (hue + 40) % 360)
        }
    };
    let content = move || match state() {
        PhotoState::Ready(url) => view! { <img src=url alt="" /> }.into_any(),
        other => {
            let (emoji, letter) = of.with(|m| {
                let letter =
                    m.name.trim().chars().next().map_or_else(|| "🍽".to_owned(), |c| c.to_uppercase().collect());
                (dish_emoji(&m.name, &m.tags), letter)
            });
            let text = if other == PhotoState::Loading { String::new() } else { emoji.map_or(letter, str::to_owned) };
            view! {
                <span class="meal-photo__placeholder" class:meal-photo__placeholder--emoji=emoji.is_some() aria-hidden="true">
                    {text}
                </span>
            }
            .into_any()
        }
    };
    view! {
        <span class=format!("meal-photo {class}") style=style>
            {content}
            {children.map(|c| c())}
        </span>
    }
}

/// The start of the recipe for a card; if it only exists as photos, a hint at them.
pub fn excerpt_or_photos(excerpt: String, has_photos: bool) -> String {
    if excerpt.is_empty() && has_photos {
        tr("📷 Rezept als Foto", "📷 Recipe as photo").to_owned()
    } else {
        excerpt
    }
}

/// Plain text with web addresses as links; nothing else is interpreted.
#[component]
pub fn LinkedText(#[prop(into)] text: String) -> impl IntoView {
    linked_text(&text)
        .into_iter()
        .map(|part| match part {
            TextPart::Text(text) => text.into_any(),
            TextPart::Link(url) => {
                let href = url.clone();
                view! { <a href=href target="_blank" rel="noopener noreferrer">{url}</a> }.into_any()
            }
        })
        .collect_view()
}

/// The preparation with its headings, steps and lists (see [`preparation_blocks`]).
fn preparation_view(recipe: &str) -> impl IntoView + use<> {
    preparation_blocks(recipe)
        .into_iter()
        .map(|block| match block {
            PreparationBlock::Heading(text) => view! { <h4>{text}</h4> }.into_any(),
            PreparationBlock::Text(text) => view! { <p><LinkedText text /></p> }.into_any(),
            PreparationBlock::Steps(steps) => {
                let steps = steps
                    .into_iter()
                    .map(|(number, text)| view! { <li value=number.to_string()><LinkedText text /></li> })
                    .collect_view();
                view! { <ol>{steps}</ol> }.into_any()
            }
            PreparationBlock::Bullets(items) => {
                let items = items.into_iter().map(|text| view! { <li><LinkedText text /></li> }).collect_view();
                view! { <ul>{items}</ul> }.into_any()
            }
        })
        .collect_view()
}

/// Ingredients as a list and the preparation in steps, for reading a recipe.
#[component]
pub fn RecipeView(
    ingredients: String,
    recipe: String,
    ingredient_photos: Vec<String>,
    recipe_photos: Vec<String>,
    empty: &'static str,
) -> impl IntoView {
    let lines = ingredient_lines(&ingredients);
    let recipe = recipe.trim().to_owned();
    let (has_ingredients, has_recipe) = (!lines.is_empty(), !recipe.is_empty());
    let nothing = !has_ingredients && !has_recipe && ingredient_photos.is_empty() && recipe_photos.is_empty();
    if nothing {
        return view! { <p class="empty">{empty}</p> }.into_any();
    }
    let ingredients = (has_ingredients || !ingredient_photos.is_empty()).then(|| {
        let items = lines
            .into_iter()
            .map(|line| match line.kind {
                IngredientKind::Item => view! { <li><LinkedText text=line.text /></li> }.into_any(),
                IngredientKind::Heading => view! { <li class="ingredients__heading">{line.text}</li> }.into_any(),
                IngredientKind::Note => view! { <li class="ingredients__note">{line.text}</li> }.into_any(),
            })
            .collect_view();
        view! {
            <section class="recipe-section">
                <h3>{tr("Zutaten", "Ingredients")}</h3>
                {has_ingredients.then(|| view! { <ul class="ingredients">{items}</ul> })}
                <PagePhotos ids=ingredient_photos label=tr("Zutaten", "Ingredients") />
            </section>
        }
    });
    let preparation = (has_recipe || !recipe_photos.is_empty()).then(|| {
        view! {
            <section class="recipe-section">
                <h3>{tr("Zubereitung", "Preparation")}</h3>
                {has_recipe.then(|| view! { <div class="recipe">{preparation_view(&recipe)}</div> })}
                <PagePhotos ids=recipe_photos label=tr("Zubereitung", "Preparation") />
            </section>
        }
    });
    view! { <div class="recipe-parts">{ingredients}{preparation}</div> }.into_any()
}

/// The star that makes a recipe a favourite.
#[component]
pub fn FavoriteButton(#[prop(into)] on: Signal<bool>, #[prop(into)] on_toggle: Callback<()>) -> impl IntoView {
    let label = move || {
        if on.get() {
            tr("Aus den Favoriten entfernen", "Remove from favourites")
        } else {
            tr("Zu den Favoriten", "Add to favourites")
        }
    };
    // Pops only when tapped, not when a favourite is shown.
    let tapped = RwSignal::new(false);
    view! {
        <button type="button" class="button button--ghost button--icon favorite-toggle"
            class:favorite-toggle--on=move || on.get() class:favorite-toggle--pop=move || on.get() && tapped.get()
            aria-pressed=move || on.get().to_string()
            aria-label=label title=label on:click=move |_| { tapped.set(true); on_toggle.run(()) }>
            <span class="favorite-toggle__star">{move || if on.get() { "★" } else { "☆" }}</span>
        </button>
    }
}
