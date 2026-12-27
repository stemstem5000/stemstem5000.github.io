//! Reading a recipe, and changing it. Every change applies at once (and is saved like any other change).

use backen_core::recipe_text::MAX_INGREDIENTS_LENGTH;
use backen_core::validation::{MAX_NOTE_LENGTH, MAX_RECIPE_LENGTH, MAX_SHORT_LENGTH};
use backen_core::{CATEGORIES, Category, Recipe, parse_tags, remove_recipe, update_recipe};
use leptos::prelude::*;
use leptos::task::spawn_local;
use recipes::shopping_link::ToShopping;
use spaces_core::lang::tr;
use spaces_core::trf;
use spaces_web::components::date_field::SwissDateInput;
use spaces_web::components::handover::use_handover;
use take_over::send::ToListButton;
use wasm_bindgen::JsCast;

use super::parts::{CloseButton, FavoriteButton, LinkedText, Modal, RecipePhoto, RecipeView, baked_text};
use super::public_recipes::{PublishPanel, SourceNote};
use crate::book_ctx::use_book;
use crate::browser::{alert, confirm};
use crate::public_api::PublicRecipes;
use recipe_web::page_photos::{PagePhotosField, PhotoChange};
use recipe_web::photos::{remember_photo, shrink_image, use_photo_source};

/// The recipe with this id, as it is now; None once it was removed.
fn recipe_signal(id: &str) -> Memo<Option<Recipe>> {
    let ctx = use_book();
    let id = id.to_owned();
    Memo::new(move |_| ctx.book.with(|b| b.recipe(&id).cloned()))
}

/// Reading a recipe: photo, the whole recipe and the details. Changing it takes «Bearbeiten».
#[component]
pub fn RecipeDetail(
    id: String,
    #[prop(into)] on_edit: Callback<()>,
    #[prop(into)] on_close: Callback<()>,
) -> impl IntoView {
    let ctx = use_book();
    let recipe = recipe_signal(&id);
    let label = recipe.with_untracked(|r| r.as_ref().map(|r| r.name.clone()).unwrap_or_default());
    let photo = Signal::derive(move || recipe.get());
    let name = move || recipe.with(|r| r.as_ref().map(|r| r.name.clone()).unwrap_or_default());
    let favorite = Signal::derive(move || recipe.with(|r| r.as_ref().is_some_and(Recipe::is_favorite)));
    let baked_today = move || recipe.with(|r| r.as_ref().and_then(|r| r.last_baked.clone())) == Some(ctx.today.get());

    let meta = move || {
        let r = recipe.get()?;
        let tags = r.tags.iter().map(|t| view! { <span class="tag">{t.clone()}</span> }).collect_view();
        Some(view! {
            <span>{r.category.emoji()} " " {r.category.label()}</span>
            {(!r.yields.trim().is_empty()).then(|| view! { <span>"◯ " {r.yields.clone()}</span> })}
            {(!r.oven.trim().is_empty()).then(|| view! { <span>"🔥 " {r.oven.clone()}</span> })}
            {tags}
        })
    };
    let status_line = move || recipe.with(|r| r.as_ref().and_then(|r| ctx.today.with(|t| baked_text(r, t))));
    let body = move || {
        recipe.get().map(|r| {
            let note = (!r.note.trim().is_empty())
                .then(|| view! { <p class="recipe-note"><LinkedText text=r.note.clone() /></p> });
            let empty = tr(
                "Noch kein Rezept. Unter «Bearbeiten» kannst du Zutaten und Zubereitung erfassen.",
                "No recipe yet. Under “Edit” you can enter ingredients and preparation.",
            );
            view! { <RecipeView ingredients=r.ingredients.clone() recipe=r.recipe.clone()
            ingredient_photos=r.ingredient_photos.clone() recipe_photos=r.recipe_photos.clone() empty /> {note} }
        })
    };
    // A memo, so the open dialog stays when something else changes.
    let has_ingredients =
        Memo::new(move |_| recipe.with(|r| r.as_ref().is_some_and(|r| !r.ingredients.trim().is_empty())));
    let to_list = {
        let id = id.clone();
        move || {
            let handover = use_handover()?;
            has_ingredients.get().then(|| {
                let (space, id) = (handover.space_id.get_value(), id.clone());
                let what = ToShopping::Recipe { app: "baking".into(), space, id };
                view! { <ToListButton what handover label=tr("Auf die Einkaufsliste", "To the shopping list") /> }
            })
        }
    };
    let toggle_favorite = {
        let id = id.clone();
        move |()| ctx.edit(|b| update_recipe(b, &id, |r| r.set_favorite(!r.is_favorite())))
    };
    let baked = {
        let id = id.clone();
        move |_| {
            let today = ctx.today.get_untracked();
            ctx.edit(|b| update_recipe(b, &id, |r| r.last_baked = Some(today)));
        }
    };

    view! {
        <Modal label on_close>
            <RecipePhoto of=photo class="meal-detail__photo" />
            <CloseButton label=tr("Schliessen", "Close") on_close />
            <div class="meal-detail">
                <div class="meal-detail__head">
                    <h2>{name}</h2>
                    <FavoriteButton on=favorite on_toggle=toggle_favorite />
                </div>
                <p class="meal-detail__meta">{meta}</p>
                <p class="meal-detail__status">{status_line}</p>
                <div class="button-row">
                    <button type="button" class="button button--primary" on:click=move |_| on_edit.run(())>{tr("Bearbeiten", "Edit")}</button>
                    {to_list}
                </div>
                {body}
                <SourceNote recipe />
                <PublishPanel recipe />
                <div class="modal__actions">
                    <button type="button" class="button" disabled=baked_today on:click=baked>
                        {move || if baked_today() { tr("Heute gebacken ✓", "Baked today ✓") } else { tr("Heute gebacken", "Baked today") }}
                    </button>
                </div>
            </div>
        </Modal>
    }
}

/// Tags are typed as comma-separated text and only turned into a list when the field is left.
#[component]
fn TagsField(id: String, initial: Vec<String>) -> impl IntoView {
    let ctx = use_book();
    let text = RwSignal::new(initial.join(", "));
    view! {
        <label class="field">
            <span class="field__label">{tr("Stichworte (mit Komma getrennt)", "Tags (separated by commas)")}</span>
            <input placeholder=tr("z. B. Weihnachten, glutenfrei", "e.g. Christmas, gluten-free") prop:value=move || text.get()
                on:input=move |ev| text.set(event_target_value(&ev))
                on:blur=move |_| {
                    let tags = parse_tags(&text.get_untracked());
                    text.set(tags.join(", "));
                    ctx.edit(|b| update_recipe(b, &id, |r| r.tags = tags));
                } />
        </label>
    }
}

#[component]
fn PhotoField(id: String, recipe: Memo<Option<Recipe>>) -> impl IntoView {
    let ctx = use_book();
    let source = use_photo_source();
    let busy = RwSignal::new(false);
    let error = RwSignal::new(None::<String>);
    let has_photo = move || recipe.with(|r| r.as_ref().is_some_and(|r| r.photo_id.is_some()));
    let set_photo = {
        let id = id.clone();
        move |photo_id: Option<String>| ctx.edit(|b| update_recipe(b, &id, |r| r.photo_id = photo_id))
    };
    let choose = {
        let set_photo = set_photo.clone();
        move |ev: leptos::ev::Event| {
            let Some(input) = ev.target().and_then(|t| t.dyn_into::<web_sys::HtmlInputElement>().ok()) else { return };
            let file = input.files().and_then(|f| f.get(0));
            input.set_value("");
            let Some(file) = file else { return };
            let (source, set_photo) = (source.clone(), set_photo.clone());
            busy.set(true);
            error.set(None);
            spawn_local(async move {
                let result = async {
                    let data_url = shrink_image(&file).await?;
                    let photo_id = source.add(&data_url).await?;
                    remember_photo(&photo_id, &data_url);
                    Ok::<_, String>(photo_id)
                }
                .await;
                match result {
                    Ok(photo_id) => set_photo(Some(photo_id)),
                    Err(message) => error.set(Some(message)),
                }
                busy.set(false);
            });
        }
    };
    let photo = Signal::derive(move || recipe.get());
    view! {
        <div class="field field--wide photo-field">
            <span class="field__label">{tr("Foto", "Photo")}</span>
            <div class="photo-field__row">
                <RecipePhoto of=photo class="photo-field__preview" />
                <div class="button-row">
                    <label class="button" class:button--disabled=move || busy.get()>
                        {move || if busy.get() { tr("Wird gespeichert …", "Saving …") } else if has_photo() { tr("Anderes Foto …", "Another photo …") } else { tr("Foto wählen …", "Choose photo …") }}
                        <input type="file" accept="image/*" class="visually-hidden" disabled=move || busy.get() on:change=choose />
                    </label>
                    <Show when=move || has_photo() && !busy.get()>
                        <button type="button" class="button button--ghost" on:click={
                            let set_photo = set_photo.clone();
                            move |_| set_photo(None)
                        }>{tr("Foto entfernen", "Remove photo")}</button>
                    </Show>
                </div>
            </div>
            {move || error.get().map(|e| view! { <p class="banner banner--error" role="alert">{e}</p> })}
        </div>
    }
}

/// Changing a recipe.
#[component]
pub fn RecipeEditor(
    id: String,
    #[prop(into)] on_done: Callback<()>,
    #[prop(into)] on_removed: Callback<()>,
) -> impl IntoView {
    let ctx = use_book();
    let api = use_context::<PublicRecipes>();
    let recipe = recipe_signal(&id);
    let Some(initial) = recipe.get_untracked() else { return ().into_any() };
    let index = {
        let id = id.clone();
        Memo::new(move |_| ctx.book.with(|b| b.recipes.iter().position(|r| r.id == id).unwrap_or(0)))
    };
    let error_at = move |field: &'static str| {
        move || {
            let path = format!("recipes.{}.{field}", index.get());
            ctx.validation.with(|v| {
                v.as_ref().err().and_then(|issues| issues.iter().find(|i| i.path == path).map(|i| i.message.clone()))
            })
        }
    };
    let update = {
        let id = id.clone();
        move |change: Box<dyn FnOnce(&mut Recipe)>| ctx.edit(|b| update_recipe(b, &id, change))
    };
    let text = move |f: fn(&Recipe) -> String| move || recipe.with(|r| r.as_ref().map(f).unwrap_or_default());

    let remove = {
        let id = id.clone();
        move |_| {
            let Some(r) = recipe.get_untracked() else { return };
            let mut message = trf!("«{}» entfernen?", "Remove “{}”?", r.name.trim());
            if r.published.is_some() {
                message
                    .push_str(tr(" Es wird auch nicht mehr veröffentlicht.", " It will also no longer be published."));
            }
            if !confirm(&message) {
                return;
            }
            let id = id.clone();
            spawn_local(async move {
                if r.published.is_some()
                    && let Some(api) = api
                    && let Err(error) = api.withdraw(r.clone()).await
                {
                    alert(&trf!(
                        "Das Rezept konnte nicht zurückgezogen werden, es bleibt deshalb: {error}",
                        "The recipe could not be withdrawn, so it stays: {error}"
                    ));
                    return;
                }
                on_removed.run(());
                ctx.edit(|b| remove_recipe(b, &id));
            });
        }
    };

    // A text field that applies every keystroke and shows its validation error.
    let text_field = {
        let update = update.clone();
        move |label: &'static str,
              field: &'static str,
              placeholder: &'static str,
              get: fn(&Recipe) -> String,
              set: fn(&mut Recipe, String)| {
            let up = update.clone();
            let error = error_at(field);
            view! {
                <label class="field" class:field--invalid=move || error().is_some()>
                    <span class="field__label">{label}</span>
                    <input maxlength=MAX_SHORT_LENGTH.to_string() placeholder=placeholder prop:value=text(get)
                        on:input=move |ev| { let v = event_target_value(&ev); up(Box::new(move |r| set(r, v))); } />
                    {move || error().map(|e| view! { <span class="field__error">{e}</span> })}
                </label>
            }
        }
    };
    let area = {
        let update = update.clone();
        move |label: &'static str,
              field: &'static str,
              placeholder: &'static str,
              (max, rows): (usize, u32),
              get: fn(&Recipe) -> String,
              set: fn(&mut Recipe, String)| {
            let textarea_class = if rows > 3 { "recipe-input" } else { "" };
            let up = update.clone();
            let error = error_at(field);
            view! {
                <label class="field" class:field--invalid=move || error().is_some()>
                    <span class="field__label">{label}</span>
                    <textarea class=textarea_class maxlength=max.to_string() rows=rows.to_string() placeholder=placeholder
                        prop:value=text(get)
                        on:input=move |ev| { let v = event_target_value(&ev); up(Box::new(move |r| set(r, v))); }></textarea>
                    {move || error().map(|e| view! { <span class="field__error">{e}</span> })}
                </label>
            }
        }
    };

    let name_error = error_at("name");
    let up_name = update.clone();
    let up_category = update.clone();
    let up_last = update.clone();
    let category = move || recipe.with(|r| r.as_ref().map(|r| r.category));
    let category_options = CATEGORIES
        .into_iter()
        .map(|c| view! { <option value=c.key() selected=move || category() == Some(c)>{c.label()}</option> })
        .collect_view();

    // A taken-over recipe: only what belongs to this book (note, «zuletzt gebacken») changes here.
    let imported = initial.source.is_some();
    let note_area = area.clone();
    let photos = move |f: fn(&Recipe) -> Vec<String>| {
        Signal::derive(move || recipe.with(|r| r.as_ref().map(f).unwrap_or_default()))
    };
    let (up_ingredients, up_recipe) = (update.clone(), update.clone());
    let set_ingredient_photos =
        move |change: PhotoChange| up_ingredients(Box::new(move |r| change.apply(&mut r.ingredient_photos)));
    let set_recipe_photos = move |change: PhotoChange| up_recipe(Box::new(move |r| change.apply(&mut r.recipe_photos)));
    let own_fields = (!imported).then(|| {
        view! {
                <label class="field field--wide" class:field--invalid=move || name_error().is_some()>
                    <span class="field__label">{tr("Name", "Name")}</span>
                    <input maxlength="100" prop:value=text(|r| r.name.clone())
                        aria-invalid=move || name_error().is_some().to_string()
                        on:input=move |ev| { let v = event_target_value(&ev); up_name(Box::new(move |r| r.name = v)); } />
                    {move || name_error().map(|e| view! { <span class="field__error">{e}</span> })}
                </label>
                <PhotoField id=id.clone() recipe />

                <label class="field">
                    <span class="field__label">{tr("Kategorie", "Category")}</span>
                    <select on:change=move |ev| {
                        if let Some(c) = Category::from_key(&event_target_value(&ev)) { up_category(Box::new(move |r| r.category = c)); }
                    }>{category_options}</select>
                </label>
                <TagsField id=id.clone() initial=initial.tags.clone() />

                {text_field(tr("Menge / Form", "Amount / tin"), "yields", tr("z. B. Springform Ø 26 cm, ca. 40 Stück", "e.g. springform tin Ø 26 cm, about 40 pieces"), |r| r.yields.clone(), |r, v| r.yields = v)}
                {text_field(tr("Backen", "Baking"), "oven", tr("z. B. 180 °C Umluft, 35–40 Min.", "e.g. 180 °C fan, 35–40 min"), |r| r.oven.clone(), |r, v| r.oven = v)}

                <div class="recipe-field">
                {area(tr("Zutaten (eine pro Zeile)", "Ingredients (one per line)"), "ingredients", tr("250 g Butter\n200 g Zucker\n4 Eier\n\nFür die Glasur:\n…", "250 g butter\n200 g sugar\n4 eggs\n\nFor the icing:\n…"),
                    (MAX_INGREDIENTS_LENGTH, 12), |r| r.ingredients.clone(), |r, v| r.ingredients = v)}
                <PagePhotosField photos=photos(|r| r.ingredient_photos.clone()) on_change=set_ingredient_photos /></div>
                <div class="recipe-field">
                {area(tr("Zubereitung", "Preparation"), "recipe", tr("Teig:\n1. …\n2. …", "Dough:\n1. …\n2. …"), (MAX_RECIPE_LENGTH, 12), |r| r.recipe.clone(), |r, v| r.recipe = v)}
                <PagePhotosField photos=photos(|r| r.recipe_photos.clone()) on_change=set_recipe_photos /></div>
        }
    });

    let last_day = Signal::derive(move || recipe.with(|r| r.as_ref().and_then(|r| r.last_baked.clone())));
    let set_last_day = move |day: Option<String>| up_last(Box::new(move |r| r.last_baked = day));

    view! {
        <Modal label=trf!("{} bearbeiten", "Edit {}", initial.name) on_close=on_done>
            <CloseButton label=tr("Fertig", "Done") plain=true on_close=on_done />
            <div class="meal-detail meal-editor">
                <div class="meal-detail__head">
                    <h2>{if imported { trf!("{}: eure Angaben", "{}: your details", initial.name) } else { tr("Rezept bearbeiten", "Edit recipe").to_owned() }}</h2>
                </div>

                {imported.then(|| view! { <div class="field--wide"><SourceNote recipe /></div> })}
                {own_fields}

                <div class="field--wide">
                    {note_area(tr("Notiz (z. B. Link zum Originalrezept, Tipps)", "Note (e.g. link to the original recipe, tips)"), "note", "", (MAX_NOTE_LENGTH, 3), |r| r.note.clone(), |r, v| r.note = v)}
                </div>

                <label class="field">
                    <span class="field__label">{tr("Zuletzt gebacken", "Last baked")}</span>
                    <SwissDateInput value=last_day on_change=set_last_day />
                </label>

                <div class="modal__actions field--wide">
                    <button type="button" class="button button--primary" on:click=move |_| on_done.run(())>{tr("Fertig", "Done")}</button>
                    <button type="button" class="button button--ghost button--danger" on:click=remove>{tr("Rezept entfernen", "Remove recipe")}</button>
                </div>
            </div>
        </Modal>
    }
    .into_any()
}
