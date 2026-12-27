//! Reading a meal, and changing it. Every change applies at once (and is saved like any other change).

use leptos::prelude::*;
use leptos::task::spawn_local;
use mahlzeiten_core::labels::{EFFORTS, FREQUENCIES};
use mahlzeiten_core::recipe_text::MAX_INGREDIENTS_LENGTH;
use mahlzeiten_core::validation::{MAX_NOTE_LENGTH, MAX_RECIPE_LENGTH};
use mahlzeiten_core::{
    CATEGORIES, Category, Effort, Frequency, Meal, MealStatus, guess_category, parse_tags, remove_meal, update_meal,
};
use recipes::shopping_link::ToShopping;
use spaces_core::lang::tr;
use spaces_core::trf;
use spaces_web::components::date_field::SwissDateInput;
use spaces_web::components::handover::use_handover;
use spaces_web::components::info::Info;
use take_over::send::ToListButton;
use wasm_bindgen::JsCast;

use super::parts::{
    CloseButton, FavoriteButton, LinkedText, MealPhoto, Modal, PhotoOf, RecipeView, is_due, slot_names, status_text,
};
use super::public_recipes::{PublishPanel, SourceNote};
use crate::browser::{alert, confirm};
use crate::plan_ctx::use_plan;
use crate::public_api::PublicRecipes;
use recipe_web::page_photos::{PagePhotosField, PhotoChange};
use recipe_web::photos::{remember_photo, shrink_image, use_photo_source};

/// The meal with this id, as it is now; None once it was removed.
fn meal_signal(id: &str) -> Memo<Option<Meal>> {
    let ctx = use_plan();
    let id = id.to_owned();
    Memo::new(move |_| ctx.plan.with(|p| p.meal(&id).cloned()))
}

/// Reading a meal: photo, the whole recipe and the details. Changing it takes «Bearbeiten».
#[component]
pub fn MealDetail(
    id: String,
    #[prop(into)] status: Signal<Option<MealStatus>>,
    #[prop(into)] on_edit: Callback<()>,
    #[prop(into)] on_close: Callback<()>,
) -> impl IntoView {
    let ctx = use_plan();
    let meal = meal_signal(&id);
    let label = meal.with_untracked(|m| m.as_ref().map(|m| m.name.clone()).unwrap_or_default());
    let photo = Signal::derive(move || {
        meal.with(|m| {
            m.as_ref().map(PhotoOf::from).unwrap_or(PhotoOf { name: String::new(), photo_id: None, tags: vec![] })
        })
    });
    let field = move |f: fn(&Meal) -> String| move || meal.with(|m| m.as_ref().map(f).unwrap_or_default());
    let meta = move || {
        let m = meal.get()?;
        let status = status.get();
        let slots = ctx.plan.with(|p| (p.settings.slots.len() > 1).then(|| slot_names(p, &m)));
        let tags = m.tags.iter().map(|t| view! { <span class="tag">{t.clone()}</span> }).collect_view();
        Some(view! {
            <span>{m.shown_category().emoji()} " " {m.shown_category().label()}</span>
            <span>"↻ " {m.frequency.short()}</span>
            <span>"⏱ " {m.effort.short()}</span>
            {slots.map(|s| view! { <span>"🍽 " {s}</span> })}
            {(!m.active).then(|| view! { <span class="tag">{tr("pausiert", "paused")}</span> })}
            {(m.active && is_due(status.as_ref())).then(|| view! { <span class="tag tag--due">{tr("fällig", "due")}</span> })}
            {tags}
        })
    };
    let status_line = move || {
        let status = status.get();
        let mut text = status_text(status.as_ref());
        if let Some(s) = status.filter(|s| s.times_eaten > 0) {
            text.push_str(&trf!(" · {}× im Plan", " · {}× in the plan", s.times_eaten));
        }
        text
    };
    let recipe = move || {
        meal.get().map(|m| {
            let empty = if m.source.is_some() {
                tr("Ohne Rezepttext.", "No recipe text.")
            } else {
                tr(
                    "Noch kein Rezept. Unter «Bearbeiten» kannst du Zutaten und Zubereitung erfassen.",
                    "No recipe yet. Under “Edit” you can enter ingredients and preparation.",
                )
            };
            let note = (!m.note.trim().is_empty())
                .then(|| view! { <p class="recipe-note"><LinkedText text=m.note.clone() /></p> });
            view! { <RecipeView ingredients=m.ingredients.clone() recipe=m.recipe.clone()
            ingredient_photos=m.ingredient_photos.clone() recipe_photos=m.recipe_photos.clone() empty /> {note} }
        })
    };
    let favorite = Signal::derive(move || meal.with(|m| m.as_ref().is_some_and(Meal::is_favorite)));
    let meal_id = id.clone();
    let toggle_favorite = move |()| ctx.edit(|p| update_meal(p, &id, |m| m.set_favorite(!m.is_favorite())));
    // A memo, so the open dialog stays when something else changes.
    let has_ingredients =
        Memo::new(move |_| meal.with(|m| m.as_ref().is_some_and(|m| !m.ingredients.trim().is_empty())));
    let to_list = move || {
        let handover = use_handover()?;
        has_ingredients.get().then(|| {
            let (space, id) = (handover.space_id.get_value(), meal_id.clone());
            let what = ToShopping::Recipe { app: "meals".into(), space, id };
            view! { <ToListButton what handover label=tr("Auf die Einkaufsliste", "To the shopping list") /> }
        })
    };
    let edit_label = move || {
        if meal.with(|m| m.as_ref().is_some_and(|m| m.source.is_some())) {
            tr("Planung anpassen", "Adjust planning")
        } else {
            tr("Bearbeiten", "Edit")
        }
    };

    view! {
        <Modal label on_close>
            <MealPhoto of=photo class="meal-detail__photo" />
            <CloseButton label=tr("Schliessen", "Close") on_close />
            <div class="meal-detail">
                <div class="meal-detail__head">
                    <h2>{field(|m| m.name.clone())}</h2>
                    <FavoriteButton on=favorite on_toggle=toggle_favorite />
                </div>
                <p class="meal-detail__meta">{meta}</p>
                <p class="meal-detail__status">{status_line}</p>
                <div class="button-row">
                    <button type="button" class="button button--primary" on:click=move |_| on_edit.run(())>{edit_label}</button>
                    {to_list}
                </div>
                {recipe}
                <SourceNote meal=meal />
                <PublishPanel meal=meal />
            </div>
        </Modal>
    }
}

/// Tags are typed as comma-separated text and only turned into a list when the field is left.
#[component]
fn TagsField(id: String, initial: Vec<String>) -> impl IntoView {
    let ctx = use_plan();
    let text = RwSignal::new(initial.join(", "));
    view! {
        <label class="field">
            <span class="field__label">{tr("Stichworte (mit Komma getrennt)", "Tags (separated by commas)")}</span>
            <input placeholder=tr("z. B. vegetarisch, Fisch", "e.g. vegetarian, fish") prop:value=move || text.get()
                on:input=move |ev| text.set(event_target_value(&ev))
                on:blur=move |_| {
                    let tags = parse_tags(&text.get_untracked());
                    text.set(tags.join(", "));
                    ctx.edit(|p| update_meal(p, &id, |m| m.tags = tags));
                } />
            <span class="field__hint">{tr("An Nachbartagen werden möglichst keine Gerichte mit gleichem Stichwort vorgeschlagen.", "Where possible, dishes with the same tag are not suggested on neighbouring days.")}</span>
        </label>
    }
}

#[component]
fn PhotoField(id: String, meal: Memo<Option<Meal>>) -> impl IntoView {
    let ctx = use_plan();
    let source = use_photo_source();
    let busy = RwSignal::new(false);
    let error = RwSignal::new(None::<String>);
    let has_photo = move || meal.with(|m| m.as_ref().is_some_and(|m| m.photo_id.is_some()));
    let set_photo = {
        let id = id.clone();
        move |photo_id: Option<String>| ctx.edit(|p| update_meal(p, &id, |m| m.photo_id = photo_id))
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
    let photo = Signal::derive(move || {
        meal.with(|m| {
            m.as_ref().map(PhotoOf::from).unwrap_or(PhotoOf { name: String::new(), photo_id: None, tags: vec![] })
        })
    });
    view! {
        <div class="field field--wide photo-field">
            <span class="field__label">{tr("Foto", "Photo")}</span>
            <div class="photo-field__row">
                <MealPhoto of=photo class="photo-field__preview" />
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

/// Changing a meal.
#[component]
pub fn MealEditor(
    id: String,
    #[prop(into)] status: Signal<Option<MealStatus>>,
    #[prop(into)] on_done: Callback<()>,
    #[prop(into)] on_removed: Callback<()>,
) -> impl IntoView {
    let ctx = use_plan();
    let api = use_context::<PublicRecipes>();
    let meal = meal_signal(&id);
    let Some(initial) = meal.get_untracked() else { return ().into_any() };
    let index = {
        let id = id.clone();
        Memo::new(move |_| ctx.plan.with(|p| p.meals.iter().position(|m| m.id == id).unwrap_or(0)))
    };
    let error_at = move |field: &'static str| {
        move || {
            let path = format!("meals.{}.{field}", index.get());
            ctx.validation.with(|v| {
                v.as_ref().err().and_then(|issues| issues.iter().find(|i| i.path == path).map(|i| i.message.clone()))
            })
        }
    };
    let update = {
        let id = id.clone();
        move |change: Box<dyn FnOnce(&mut Meal)>| ctx.edit(|p| update_meal(p, &id, change))
    };
    let text = move |f: fn(&Meal) -> String| move || meal.with(|m| m.as_ref().map(f).unwrap_or_default());
    // An imported recipe: only how it is planned can be changed here.
    let imported = initial.source.is_some();
    let slots = Memo::new(move |_| ctx.plan.with(|p| p.settings.slots.clone()));

    let remove = {
        let id = id.clone();
        move |_| {
            let Some(meal) = meal.get_untracked() else { return };
            let uses = ctx.plan.with_untracked(|p| {
                p.entries.iter().filter(|e| e.meal_id.as_deref() == Some(meal.id.as_str())).count()
            });
            let mut message = if uses > 0 {
                trf!(
                    "«{}» entfernen? Es steht {uses}× im Plan (auch im Verlauf); diese Einträge werden ebenfalls entfernt. \
                     Tipp: «Im Vorschlag» ausschalten behält den Verlauf.",
                    "Remove “{}”? It is in the plan {uses}× (also in the past); these entries are removed too. Tip: switching off “Suggested” keeps the past.",
                    meal.name
                )
            } else {
                trf!("«{}» entfernen?", "Remove “{}”?", meal.name)
            };
            if meal.published.is_some() {
                message
                    .push_str(tr(" Es wird auch nicht mehr veröffentlicht.", " It will also no longer be published."));
            }
            if !confirm(&message) {
                return;
            }
            let id = id.clone();
            spawn_local(async move {
                if meal.published.is_some()
                    && let Some(api) = api
                    && let Err(error) = api.withdraw(meal.clone()).await
                {
                    alert(&trf!(
                        "Das Rezept konnte nicht zurückgezogen werden, das Gericht bleibt deshalb: {error}",
                        "The recipe could not be withdrawn, so the dish stays: {error}"
                    ));
                    return;
                }
                on_removed.run(());
                ctx.edit(|p| remove_meal(p, &id));
            });
        }
    };

    let toggle_slot = {
        let update = update.clone();
        move |slot_id: String, on: bool| {
            let all: Vec<String> = slots.with_untracked(|s| s.iter().map(|s| s.id.clone()).collect());
            update(Box::new(move |m: &mut Meal| {
                // An empty list means «every slot»; unticking one makes the list explicit.
                let mut next = if m.slot_ids.is_empty() { all.clone() } else { m.slot_ids.clone() };
                if on {
                    next.push(slot_id);
                } else {
                    next.retain(|s| *s != slot_id);
                }
                m.slot_ids = if next.len() == all.len() {
                    Vec::new()
                } else {
                    all.into_iter().filter(|id| next.contains(id)).collect()
                };
            }));
        }
    };

    let title = if imported {
        trf!("{}: Planung", "{}: planning", initial.name)
    } else {
        tr("Gericht bearbeiten", "Edit dish").to_owned()
    };
    let name_error = error_at("name");
    let ingredients_error = error_at("ingredients");
    let recipe_error = error_at("recipe");
    let note_error = error_at("note");
    let up = update.clone();
    let own_fields = (!imported).then(|| {
        let up = update.clone();
        view! {
            <label class="field field--wide" class:field--invalid=move || name_error().is_some()>
                <span class="field__label">{tr("Name", "Name")}</span>
                <input maxlength="100" prop:value=text(|m| m.name.clone())
                    aria-invalid=move || name_error().is_some().to_string()
                    on:input=move |ev| { let v = event_target_value(&ev); up(Box::new(move |m| m.name = v)); } />
                {move || name_error().map(|e| view! { <span class="field__error">{e}</span> })}
            </label>
            <PhotoField id=id.clone() meal />
        }
    });
    let effort_field = (!imported).then(|| {
        let up = update.clone();
        let current = move || meal.with(|m| m.as_ref().map(|m| m.effort));
        let options = EFFORTS.iter().map(|e| {
            let e = *e;
            view! { <option value=e.key() selected=move || current() == Some(e)>{e.label()}</option> }
        }).collect_view();
        view! {
            <label class="field">
                <span class="field__label">{tr("Aufwand", "Effort")} <Info about=tr("Aufwand", "Effort")>{tr("An welchen Tagen das passt, legst du unter «Vorgaben» fest.", "You set which days this fits under “Preferences”.")}</Info></span>
                <select aria-label=tr("Aufwand", "Effort") on:change=move |ev| {
                    if let Some(effort) = Effort::from_key(&event_target_value(&ev)) { up(Box::new(move |m| m.effort = effort)); }
                }>{options}</select>
            </label>
        }
    });
    let category_field = (!imported).then(|| {
        let up = update.clone();
        let current = move || meal.with(|m| m.as_ref().and_then(|m| m.category));
        let guessed = move || meal.with(|m| m.as_ref().map(|m| guess_category(&m.name, &m.tags).label()));
        let options = CATEGORIES
            .into_iter()
            .map(|c| view! { <option value=c.key() selected=move || current() == Some(c)>{c.label()}</option> })
            .collect_view();
        view! {
            <label class="field">
                <span class="field__label">{tr("Kategorie", "Category")} <Info about=tr("Kategorie", "Category")>{tr("Automatisch richtet sich nach Name und Stichworten.", "Automatic goes by the name and tags.")}</Info></span>
                <select aria-label=tr("Kategorie", "Category") on:change=move |ev| {
                    let category = Category::from_key(&event_target_value(&ev));
                    up(Box::new(move |m| m.category = category));
                }>
                    <option value="" selected=move || current().is_none()>{tr("Automatisch: ", "Automatic: ")} {guessed}</option>
                    {options}
                </select>
            </label>
        }
    });
    let tags_field = (!imported).then(|| view! { <TagsField id=id.clone() initial=initial.tags.clone() /> });
    let recipe_fields = (!imported).then(|| {
        let (up1, up2, up3, up4) = (update.clone(), update.clone(), update.clone(), update.clone());
        let photos = move |f: fn(&Meal) -> Vec<String>| Signal::derive(move || meal.with(|m| m.as_ref().map(f).unwrap_or_default()));
        let set_ingredient_photos = move |change: PhotoChange| up3(Box::new(move |m| change.apply(&mut m.ingredient_photos)));
        let set_recipe_photos = move |change: PhotoChange| up4(Box::new(move |m| change.apply(&mut m.recipe_photos)));
        view! {
            <div class="recipe-field"><label class="field" class:field--invalid=move || ingredients_error().is_some()>
                <span class="field__label">{tr("Zutaten (eine pro Zeile)", "Ingredients (one per line)")}</span>
                <textarea class="recipe-input" maxlength=MAX_INGREDIENTS_LENGTH.to_string() rows="12"
                    placeholder=tr("Für 4 Personen\n400 g Pasta\n1 Zwiebel\n\nFür die Sauce:\n…", "For 4 people\n400 g pasta\n1 onion\n\nFor the sauce:\n…")
                    prop:value=text(|m| m.ingredients.clone())
                    on:input=move |ev| { let v = event_target_value(&ev); up1(Box::new(move |m| m.ingredients = v)); }></textarea>
                {move || ingredients_error().map(|e| view! { <span class="field__error">{e}</span> })}
            </label>
            <PagePhotosField photos=photos(|m| m.ingredient_photos.clone()) on_change=set_ingredient_photos /></div>
            <div class="recipe-field"><label class="field" class:field--invalid=move || recipe_error().is_some()>
                <span class="field__label">{tr("Zubereitung", "Preparation")}</span>
                <textarea class="recipe-input" maxlength=MAX_RECIPE_LENGTH.to_string() rows="12" placeholder=tr("Für die Sauce:\n1. …\n2. …", "For the sauce:\n1. …\n2. …")
                    prop:value=text(|m| m.recipe.clone())
                    on:input=move |ev| { let v = event_target_value(&ev); up2(Box::new(move |m| m.recipe = v)); }></textarea>
                {move || recipe_error().map(|e| view! { <span class="field__error">{e}</span> })}
            </label>
            <PagePhotosField photos=photos(|m| m.recipe_photos.clone()) on_change=set_recipe_photos /></div>
        }
    });
    let frequency = move || meal.with(|m| m.as_ref().map(|m| m.frequency));
    let frequency_options = FREQUENCIES
        .iter()
        .map(|f| {
            let f = *f;
            view! { <option value=f.key() selected=move || frequency() == Some(f)>{f.label()}</option> }
        })
        .collect_view();
    let slot_boxes = move || {
        let list = slots.get();
        (list.len() > 1).then(|| {
            let boxes = list.into_iter().map(|slot| {
                let slot_id = slot.id.clone();
                let checked = {
                    let slot_id = slot_id.clone();
                    move || meal.with(|m| m.as_ref().is_some_and(|m| m.slot_ids.is_empty() || m.slot_ids.contains(&slot_id)))
                };
                let toggle = toggle_slot.clone();
                view! {
                    <label class="checkbox">
                        <input type="checkbox" prop:checked=checked on:change=move |ev| toggle(slot_id.clone(), event_target_checked(&ev)) />
                        {slot.shown_name().to_owned()}
                    </label>
                }
            }).collect_view();
            view! {
                <fieldset class="field checkbox-group field--wide">
                    <legend class="field__label">{tr("Passt zu", "Fits")}</legend>
                    {boxes}
                </fieldset>
            }
        })
    };
    let (up_freq, up_last, up_note, up_active) = (up.clone(), up.clone(), up.clone(), up);

    let last_day = Signal::derive(move || meal.with(|m| m.as_ref().and_then(|m| m.last_cooked.clone())));
    let set_last_day = move |day: Option<String>| up_last(Box::new(move |m| m.last_cooked = day));

    view! {
        <Modal label=trf!("{} bearbeiten", "Edit {}", initial.name) on_close=on_done>
            <CloseButton label=tr("Fertig", "Done") plain=true on_close=on_done />
            <div class="meal-detail meal-editor">
                <div class="meal-detail__head">
                    <h2>{title}</h2>
                </div>

                {imported.then(|| view! { <div class="field--wide"><SourceNote meal=meal /></div> })}
                {own_fields}

                <label class="field">
                    <span class="field__label">{tr("Wie oft", "How often")}</span>
                    <select on:change=move |ev| {
                        if let Some(f) = Frequency::from_key(&event_target_value(&ev)) { up_freq(Box::new(move |m| m.frequency = f)); }
                    }>{frequency_options}</select>
                </label>
                {effort_field}
                {category_field}
                {tags_field}

                {recipe_fields}

                <label class="field field--wide" class:field--invalid=move || note_error().is_some()>
                    <span class="field__label">{tr("Notiz (z. B. Link zum Originalrezept)", "Note (e.g. link to the original recipe)")}</span>
                    <textarea maxlength=MAX_NOTE_LENGTH.to_string() rows="2" prop:value=text(|m| m.note.clone())
                        on:input=move |ev| { let v = event_target_value(&ev); up_note(Box::new(move |m| m.note = v)); }></textarea>
                    {move || note_error().map(|e| view! { <span class="field__error">{e}</span> })}
                </label>

                <label class="field">
                    <span class="field__label">
                        {tr("Zuletzt gekocht (vor dem Plan)", "Last cooked (before the plan)")}
                        <Info about=tr("Zuletzt gekocht", "Last cooked")>{tr("Damit der erste Vorschlag weiss, was länger her ist. Danach zählt der Plan.", "So the first suggestion knows what was longer ago. After that, the plan counts.")}</Info>
                    </span>
                    <SwissDateInput value=last_day on_change=set_last_day />
                </label>
                {slot_boxes}

                <div class="meal__detail-actions field--wide">
                    <label class="checkbox">
                        <input type="checkbox" prop:checked=move || meal.with(|m| m.as_ref().is_some_and(|m| m.active))
                            on:change=move |ev| { let on = event_target_checked(&ev); up_active(Box::new(move |m| m.active = on)); } />
                        {tr("Im Vorschlag (ausschalten pausiert das Gericht, z. B. ausserhalb der Saison)", "Suggested (switch off to pause the dish, e.g. out of season)")}
                    </label>
                    {move || status.get().filter(|s| s.times_eaten > 0).map(|s| view! { <span class="muted">{s.times_eaten} {tr("× im Verlauf", "× in the past")}</span> })}
                </div>

                <div class="modal__actions field--wide">
                    <button type="button" class="button button--primary" on:click=move |_| on_done.run(())>{tr("Fertig", "Done")}</button>
                    <button type="button" class="button button--ghost button--danger" on:click=remove>{tr("Gericht entfernen", "Remove dish")}</button>
                </div>
            </div>
        </Modal>
    }
    .into_any()
}
