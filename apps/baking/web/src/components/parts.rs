//! Small building blocks: dialog, recipe photo, recipe text.

use backen_core::emoji::{placeholder_hue, recipe_emoji};
use backen_core::format::format_ago;
use backen_core::recipe_text::{
    IngredientKind, PreparationBlock, TextPart, ingredient_lines, linked_text, preparation_blocks,
};
use backen_core::{Recipe, dates::days_between};
use leptos::html;
use leptos::prelude::*;
use wasm_bindgen::JsCast;

use super::page_photos::PagePhotos;
use crate::photos::{PhotoContext, PhotoState, photo_state};

/// «zuletzt gebacken vor 3 Wochen», or nothing if never.
pub fn baked_text(recipe: &Recipe, today: &str) -> Option<String> {
    let last = recipe.last_baked.as_deref()?;
    Some(format!("zuletzt gebacken {}", format_ago(days_between(last, today))))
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

/// The photo of a recipe, or a coloured placeholder with a symbol.
#[component]
pub fn RecipePhoto(
    #[prop(into)] of: Signal<Option<Recipe>>,
    class: &'static str,
    #[prop(optional)] children: Option<Children>,
) -> impl IntoView {
    let source = expect_context::<PhotoContext>();
    let state = move || {
        of.with(|r| r.as_ref().and_then(|r| r.photo_id.clone()))
            .map_or(PhotoState::None, |id| photo_state(&id, source.get_value()).get())
    };
    let style = move || match state() {
        PhotoState::Ready(_) => String::new(),
        _ => {
            let hue = of.with(|r| placeholder_hue(r.as_ref().map_or("", |r| r.name.as_str())));
            format!("background: linear-gradient(135deg, hsl({hue} 70% 85%), hsl({} 65% 72%))", hue + 15)
        }
    };
    let content = move || match state() {
        PhotoState::Ready(url) => view! { <img src=url alt="" /> }.into_any(),
        other => {
            let emoji = of.with(|r| r.as_ref().and_then(|r| recipe_emoji(&r.name, Some(r))).unwrap_or("🧁"));
            let text = if other == PhotoState::Loading { "" } else { emoji };
            view! {
                <span class="meal-photo__placeholder meal-photo__placeholder--emoji" aria-hidden="true">{text}</span>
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

/// The ✕ in the upper right corner of a dialog; `plain` where no photo is behind it.
#[component]
pub fn CloseButton(
    label: &'static str,
    #[prop(optional)] plain: bool,
    #[prop(into)] on_close: Callback<()>,
) -> impl IntoView {
    view! {
        <button type="button" class="modal__close" class:modal__close--plain=plain aria-label=label
            on:click=move |_| on_close.run(())>"✕"</button>
    }
}

/// The start of the recipe for a card; if it only exists as photos, a hint at them.
pub fn excerpt_or_photos(excerpt: String, has_photos: bool) -> String {
    if excerpt.is_empty() && has_photos { "📷 Rezept als Foto".to_owned() } else { excerpt }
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
                <h3>"Zutaten"</h3>
                {has_ingredients.then(|| view! { <ul class="ingredients">{items}</ul> })}
                <PagePhotos ids=ingredient_photos label="Zutaten" />
            </section>
        }
    });
    let preparation = (has_recipe || !recipe_photos.is_empty()).then(|| {
        view! {
            <section class="recipe-section">
                <h3>"Zubereitung"</h3>
                {has_recipe.then(|| view! { <div class="recipe">{preparation_view(&recipe)}</div> })}
                <PagePhotos ids=recipe_photos label="Zubereitung" />
            </section>
        }
    });
    view! { <div class="recipe-parts">{ingredients}{preparation}</div> }.into_any()
}

/// The star that makes a recipe a favourite.
#[component]
pub fn FavoriteButton(#[prop(into)] on: Signal<bool>, #[prop(into)] on_toggle: Callback<()>) -> impl IntoView {
    let label = move || if on.get() { "Aus den Favoriten entfernen" } else { "Zu den Favoriten" };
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
