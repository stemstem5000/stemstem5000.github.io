//! What all households published: importing keeps a recipe linked to its
//! author, a copy is the household's own. Plus publishing the own meals.

use leptos::prelude::*;
use leptos::task::spawn_local;
use mahlzeiten_core::recipe_text::card_excerpt;
use mahlzeiten_core::{CATEGORIES, Category, Meal, MealPlan, detach_meal, import_recipe, imported_meal, update_meal};
use recipes::shopping_link::ToShopping;
use take_over::send::ToListButton;
use spaces_web::components::card_size::{CardSizeButton, LargeCards};
use spaces_web::components::handover::use_handover;

use super::parts::{
    CategoryChips, CloseButton, FavoriteButton, MealPhoto, Modal, PhotoOf, RecipeView, excerpt_or_photos, nothing_found,
};
use crate::browser::{compare_names, confirm, search_text};
use crate::plan_ctx::use_plan;
use crate::public_api::{ChangeStatus, PublicEntry, PublicRecipes, PublicState};

fn matches(entry: &PublicEntry, query: &str) -> bool {
    let q = search_text(query.trim());
    if q.is_empty() {
        return true;
    }
    let r = &entry.listed.public.recipe;
    [&r.name, &entry.author, &r.ingredients, &r.recipe]
        .into_iter()
        .chain(r.tags.iter())
        .any(|text| search_text(text).contains(&q))
}

/// What this household has of a published recipe: its own original, or the linked one.
fn here<'a>(plan: &'a MealPlan, entry: &PublicEntry) -> Option<&'a Meal> {
    let recipe = &entry.listed.public.recipe;
    if entry.own {
        plan.meals.iter().find(|r| r.published.as_ref().is_some_and(|p| p.recipe_id == recipe.recipe_id))
    } else {
        imported_meal(plan, &recipe.household_id, &recipe.recipe_id)
    }
}

/// How the published recipes are listed.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Order {
    Newest,
    Name,
    Author,
    Category,
    Effort,
}

impl Order {
    const ALL: [(Order, &'static str, &'static str); 5] = [
        (Order::Newest, "newest", "neueste zuerst"),
        (Order::Name, "name", "nach Name"),
        (Order::Author, "author", "nach Haushalt"),
        (Order::Category, "category", "nach Kategorie"),
        (Order::Effort, "effort", "schnelle zuerst"),
    ];

    fn sort(self, entries: &mut [PublicEntry]) {
        fn recipe(e: &PublicEntry) -> &mahlzeiten_core::SharedRecipe {
            &e.listed.public.recipe
        }
        let by_name = |a: &PublicEntry, b: &PublicEntry| compare_names(&recipe(a).name, &recipe(b).name);
        match self {
            Order::Newest => entries.sort_by(|a, b| b.listed.public.published_at.cmp(&a.listed.public.published_at)),
            Order::Name => entries.sort_by(by_name),
            Order::Author => entries.sort_by(|a, b| compare_names(&a.author, &b.author).then_with(|| by_name(a, b))),
            Order::Category => {
                let rank = |e: &PublicEntry| CATEGORIES.iter().position(|c| *c == recipe(e).shown_category());
                entries.sort_by(|a, b| rank(a).cmp(&rank(b)).then_with(|| by_name(a, b)));
            }
            Order::Effort => entries
                .sort_by(|a, b| recipe(a).effort.rank().cmp(&recipe(b).effort.rank()).then_with(|| by_name(a, b))),
        }
    }
}

/// The published recipes of all households.
#[component]
pub fn PublicRecipeList(
    #[prop(into)] on_taken: Callback<String>,
    /// Open an own published recipe in the editor (by its id here).
    #[prop(into)]
    on_edit: Callback<String>,
) -> impl IntoView {
    let ctx = use_plan();
    let large = expect_context::<LargeCards>();
    let api = expect_context::<PublicRecipes>();
    let query = RwSignal::new(String::new());
    let order = RwSignal::new(Order::Newest);
    let filter = RwSignal::new(None::<Category>);
    let used_categories = Memo::new(move |_| match &*api.state.read() {
        PublicState::Ready { entries, .. } => CATEGORIES
            .into_iter()
            .filter(|c| entries.iter().any(|e| e.listed.public.recipe.shown_category() == *c))
            .collect::<Vec<_>>(),
        _ => vec![],
    });
    let open = RwSignal::new(None::<(String, String)>);

    let copy = move |entry: PublicEntry| {
        let recipe = entry.listed.public.recipe;
        let mut meal_id = String::new();
        ctx.edit(|p| meal_id = import_recipe(p, &recipe, true));
        open.set(None);
        on_taken.run(meal_id);
    };

    let card = move |entry: PublicEntry| {
        let recipe = entry.listed.public.recipe.clone();
        let key = (recipe.household_id.clone(), recipe.recipe_id.clone());
        let favorite = {
            let entry = entry.clone();
            move || ctx.plan.with(|p| here(p, &entry).is_some_and(Meal::is_favorite))
        };
        let excerpt = excerpt_or_photos(card_excerpt(&recipe.ingredients, &recipe.recipe), recipe.has_page_photos());
        let tags = (!recipe.tags.is_empty()).then(|| {
            let tags = recipe.tags.iter().map(|t| view! { <span class="tag">{t.clone()}</span> }).collect_view();
            view! { <span class="meal-card__tags">{tags}</span> }
        });
        view! {
            <li>
                <button type="button" class="meal-card" on:click=move |_| open.set(Some(key.clone()))>
                    <MealPhoto of=PhotoOf::from(&recipe) class="meal-card__photo">
                        <span class="meal-card__badges">
                            {entry.own.then(|| view! { <span class="badge">"eigenes"</span> })}
                            <Show when=favorite.clone()><span class="badge badge--favorite" title="Favorit">"★"</span></Show>
                        </span>
                    </MealPhoto>
                    <span class="meal-card__body">
                        <span class="meal-card__name">{recipe.name.clone()}</span>
                        <span class="meal-card__meta">
                            <span title="Kategorie">{recipe.shown_category().label()}</span>
                            <span title="Aufwand">"⏱ " {recipe.effort.short()}</span>
                            <span title="Rezept von">"👤 " {entry.author.clone()}</span>
                        </span>
                        {tags}
                        {if excerpt.is_empty() {
                            view! { <span class="meal-card__recipe meal-card__recipe--empty">"Ohne Rezepttext"</span> }.into_any()
                        } else {
                            view! { <span class="meal-card__recipe">{excerpt}</span> }.into_any()
                        }}
                    </span>
                </button>
            </li>
        }
    };

    let content = move || {
        match api.state.get() {
        PublicState::Loading => view! { <p class="muted">"Lade veröffentlichte Rezepte …"</p> }.into_any(),
        PublicState::Error(message) => view! {
            <div class="stack">
                <p class="banner banner--error" role="alert">{message}</p>
                <div><button type="button" class="button" on:click=move |_| api.reload()>"Erneut versuchen"</button></div>
            </div>
        }
        .into_any(),
        PublicState::Ready { entries, rejected } => {
            let total = entries.len();
            let mut shown: Vec<PublicEntry> = entries
                .into_iter()
                .filter(|e| filter.get().is_none_or(|c| e.listed.public.recipe.shown_category() == c))
                .filter(|e| query.with(|q| matches(e, q)))
                .collect();
            order.get().sort(&mut shown);
            let list = if total == 0 {
                view! { <p class="empty">"Noch keine veröffentlichten Rezepte. Öffne eines eurer Gerichte und wähle «Veröffentlichen»."</p> }.into_any()
            } else if shown.is_empty() {
                view! { <p class="empty">{nothing_found(&query.get_untracked())}</p> }.into_any()
            } else {
                view! { <ul class="meal-grid" class:meal-grid--large=move || large.get()>{shown.into_iter().map(card).collect_view()}</ul> }.into_any()
            };
            let rejected_note = (rejected > 0).then(|| {
                let text = if rejected == 1 {
                    "Eine Datei wird nicht angezeigt: Sie stammt nicht vom angegebenen Haushalt oder wurde danach von jemand anderem verändert.".to_owned()
                } else {
                    format!("{rejected} Dateien werden nicht angezeigt: Sie stammen nicht vom angegebenen Haushalt oder wurden danach von jemand anderem verändert.")
                };
                view! { <p class="muted">{text}</p> }
            });
            view! {
                <div class="meal-toolbar">
                    <div class="meal-toolbar__filters">
                        <input type="search" placeholder="Suchen" aria-label="Veröffentlichte Rezepte suchen"
                            prop:value=move || query.get() on:input=move |ev| query.set(event_target_value(&ev)) />
                        <select aria-label="Sortieren" on:change=move |ev| {
                            let value = event_target_value(&ev);
                            if let Some((o, _, _)) = Order::ALL.into_iter().find(|(_, v, _)| *v == value) {
                                order.set(o);
                            }
                        }>
                            {Order::ALL.into_iter().map(|(o, value, label)| view! {
                                <option value=value selected=move || order.get() == o>{label}</option>
                            }).collect_view()}
                        </select>
                        <button type="button" class="button button--ghost button--icon" on:click=move |_| api.reload()
                            title="Veröffentlichte Rezepte neu laden" aria-label="Veröffentlichte Rezepte neu laden">"↻"</button>
                        <CardSizeButton />
                    </div>
                </div>
                <CategoryChips used=used_categories filter />
                {move || api.outdated.get().map(|reason| view! {
                    <p class="muted" role="status">"Das ist der letzte Stand auf diesem Gerät. " {reason}</p>
                })}
                {list}
                {rejected_note}
            }
            .into_any()
        }
    }
    };

    let detail = move || {
        let (household_id, recipe_id) = open.get()?;
        let entry = api.find(&household_id, &recipe_id)?;
        Some(
            view! { <PublicRecipeDetail entry copy on_edit=move |id: String| { open.set(None); on_edit.run(id); } on_close=move || open.set(None) /> },
        )
    };

    view! { {content} {detail} }
}

#[component]
fn PublicRecipeDetail(
    entry: PublicEntry,
    /// Makes an own recipe of it.
    copy: impl Fn(PublicEntry) + Copy + Send + Sync + 'static,
    #[prop(into)] on_edit: Callback<String>,
    #[prop(into)] on_close: Callback<()>,
) -> impl IntoView {
    let ctx = use_plan();
    let recipe = entry.listed.public.recipe.clone();
    let author = if entry.own { format!("{} (ihr)", entry.author) } else { entry.author.clone() };
    let note = {
        let entry = entry.clone();
        move || {
            if entry.own {
                return "Das ist euer Rezept. Änderungen werden mit «Fertig» im Bearbeiten für alle veröffentlicht."
                    .to_owned();
            }
            let planned = ctx.plan.with(|p| here(p, &entry).filter(|m| m.is_favorite()).map(|m| m.can_be_suggested()));
            match planned {
                Some(true) => {
                    "In euren Favoriten: Der Plan schlägt es vor, neue Versionen kommen von selbst. Wie oft ihr es kocht, \
                     stellt ihr unter «Favoriten» ein."
                        .to_owned()
                }
                Some(false) => "In euren Favoriten, aber im Plan pausiert. Neue Versionen kommen von selbst.".to_owned(),
                None => format!(
                    "Mit dem Stern kommt es in eure Favoriten und wird im Plan vorgeschlagen. Ändern kann es nur {}; neue \
                     Versionen kommen von selbst. «Als Kopie» macht ein eigenes Gericht daraus, das ihr frei bearbeiten könnt.",
                    entry.author
                ),
            }
        }
    };
    let tags = recipe.tags.iter().map(|t| view! { <span class="tag">{t.clone()}</span> }).collect_view();
    // The own recipe this was published from, to change it right here.
    let own_id = entry.own.then(|| ctx.plan.with_untracked(|p| here(p, &entry).map(|r| r.id.clone()))).flatten();
    let favorite = {
        let entry = entry.clone();
        Signal::derive(move || ctx.plan.with(|p| here(p, &entry).is_some_and(Meal::is_favorite)))
    };
    let toggle_favorite = {
        let entry = entry.clone();
        Callback::new(move |()| {
            let on = !favorite.get_untracked();
            ctx.edit(|p| match here(p, &entry).map(|r| r.id.clone()) {
                Some(id) => update_meal(p, &id, |r| r.set_favorite(on)),
                None if !entry.own => {
                    import_recipe(p, &entry.listed.public.recipe, false);
                }
                None => {}
            });
        })
    };
    // An own one whose original is gone here has nothing to put the star on.
    let has_star = !entry.own || own_id.is_some();
    let own = entry.own;
    let to_list = use_handover().filter(|_| !recipe.ingredients.trim().is_empty()).map(|handover| {
        let (space, id) = (recipe.household_id.clone(), recipe.recipe_id.clone());
        let what = ToShopping::Published { app: "meals".into(), space, id };
        view! { <ToListButton what handover label="Auf die Einkaufsliste" /> }
    });
    view! {
        <Modal label=recipe.name.clone() on_close>
            <MealPhoto of=PhotoOf::from(&recipe) class="meal-detail__photo" />
            <CloseButton label="Schliessen" on_close />
            <div class="meal-detail">
                <div class="meal-detail__head">
                    <h2>{recipe.name.clone()}</h2>
                    {has_star.then(|| view! { <FavoriteButton on=favorite on_toggle=toggle_favorite /> })}
                </div>
                <p class="meal-detail__meta">
                    <span>{recipe.shown_category().emoji()} " " {recipe.shown_category().label()}</span>
                    <span>"⏱ " {recipe.effort.short()}</span>
                    <span>"👤 " {author}</span>
                    {tags}
                </p>
                <div class="button-row">
                    {own_id.map(|id| view! {
                        <button type="button" class="button button--primary" on:click=move |_| on_edit.run(id.clone())>"Bearbeiten"</button>
                    })}
                    {to_list}
                </div>
                <RecipeView ingredients=recipe.ingredients.clone() recipe=recipe.recipe.clone()
                ingredient_photos=recipe.ingredient_photos.clone() recipe_photos=recipe.recipe_photos.clone() empty="Ohne Rezepttext." />
                <p class="muted">{note}</p>
                <div class="modal__actions">
                    <Show when=move || !own && !favorite.get()>
                        <button type="button" class="button button--primary" on:click=move |_| toggle_favorite.run(())>"☆ Zu den Favoriten"</button>
                    </Show>
                    {(!own).then(|| view! {
                        <button type="button" class="button" on:click=move |_| copy(entry.clone())>"Als Kopie übernehmen"</button>
                    })}
                    <button type="button" class="button button--ghost" on:click=move |_| on_close.run(())>"Schliessen"</button>
                </div>
            </div>
        </Modal>
    }
}

/// For a meal imported from another household: where it comes from, and turning it into an own copy.
#[component]
pub fn SourceNote(#[prop(into)] meal: Signal<Option<Meal>>) -> impl IntoView {
    let ctx = use_plan();
    let api = use_context::<PublicRecipes>();
    move || {
        let meal = meal.get()?;
        let source = meal.source.clone()?;
        let author = api.map_or_else(|| "einem anderen Haushalt".to_owned(), |a| a.author_of(&source.household_id));
        let gone = api.is_some_and(|a| a.is_ready() && a.find(&source.household_id, &source.recipe_id).is_none());
        let text = if gone {
            "Es ist nicht mehr veröffentlicht; ihr behaltet die letzte Version."
        } else {
            "Name, Foto, Aufwand, Kategorie, Stichworte und Rezept kann nur dieser Haushalt ändern. Wie oft und wann ihr es kocht, bestimmt ihr."
        };
        let copy = {
            let author = author.clone();
            move |_| {
                let message = format!(
                    "«{}» in ein eigenes Rezept umwandeln? Ihr könnt es dann frei bearbeiten; Änderungen von {author} kommen nicht mehr an.",
                    meal.name
                );
                if confirm(&message) {
                    ctx.edit(|p| detach_meal(p, &meal.id));
                }
            }
        };
        Some(view! {
            <div class="public-panel">
                <p><strong>"Rezept von " {author} "."</strong> " " {text}</p>
                <button type="button" class="button" on:click=copy>"In eigenes Rezept umwandeln"</button>
            </div>
        })
    }
}

/// For an own meal in the shared mode: publishing it for the other households, updating or withdrawing it.
#[component]
pub fn PublishPanel(#[prop(into)] meal: Signal<Option<Meal>>) -> impl IntoView {
    let ctx = use_plan();
    let api = use_context::<PublicRecipes>();
    let busy = RwSignal::new(false);
    let error = RwSignal::new(None::<String>);
    let Some(api) = api else { return ().into_any() };

    let run = move |action: std::pin::Pin<Box<dyn std::future::Future<Output = Result<(), String>>>>| {
        busy.set(true);
        error.set(None);
        spawn_local(async move {
            if let Err(message) = action.await {
                error.set(Some(message));
            }
            busy.set(false);
        });
    };
    let publish = move |_| {
        let Some(meal) = meal.get_untracked() else { return };
        run(Box::pin(async move {
            let published = api.publish(meal.clone()).await?;
            ctx.edit(|p| update_meal(p, &meal.id, |m| m.published = Some(published)));
            Ok(())
        }));
    };
    let withdraw = move |_| {
        let Some(meal) = meal.get_untracked() else { return };
        let message = format!(
            "«{}» nicht mehr veröffentlichen? Haushalte, die es in den Favoriten haben, behalten die letzte Version.",
            meal.name
        );
        if !confirm(&message) {
            return;
        }
        run(Box::pin(async move {
            api.withdraw(meal.clone()).await?;
            ctx.edit(|p| update_meal(p, &meal.id, |m| m.published = None));
            Ok(())
        }));
    };

    let view = move || {
        let meal = meal.get().filter(|m| m.source.is_none())?;
        let ready = api.is_ready();
        let entry = meal.published.as_ref().and_then(|p| api.find(&api.household_id(), &p.recipe_id));
        let status = api.change_status(&meal.id);
        let can_publish = !meal.name.trim().is_empty() && ready && !busy.get();
        let text = if meal.published.is_none() {
            "Nur für euch. Veröffentlicht sehen es alle Haushalte und können es zu ihren Favoriten nehmen oder kopieren; ändern könnt es nur ihr. Spätere Änderungen werden mit «Fertig» im Bearbeiten veröffentlicht.".to_owned()
        } else if !ready {
            "Veröffentlicht.".to_owned()
        } else if entry.is_none() {
            "Veröffentlicht, aber im Repository nicht mehr zu finden – vielleicht hat es jemand gelöscht.".to_owned()
        } else {
            match &status {
                _ if busy.get() => "Veröffentlicht. Die Änderungen werden gerade veröffentlicht …".to_owned(),
                Some(ChangeStatus::Publishing) => {
                    "Veröffentlicht. Die Änderungen werden gerade veröffentlicht …".to_owned()
                }
                Some(ChangeStatus::Failed(message)) => {
                    format!("Veröffentlicht, aber die Änderungen konnten nicht veröffentlicht werden: {message}")
                }
                Some(ChangeStatus::Pending) => {
                    "Veröffentlicht. Seither geändert: die anderen sehen noch die alte Version.".to_owned()
                }
                None => "Veröffentlicht und aktuell. Änderungen werden mit «Fertig» im Bearbeiten veröffentlicht."
                    .to_owned(),
            }
        };
        let busy_label = move |label: &'static str| if busy.get() { "Wird veröffentlicht …" } else { label };
        let first = meal.published.is_none().then(|| view! {
            <button type="button" class="button" disabled=!can_publish on:click=publish>{busy_label("Veröffentlichen")}</button>
        });
        let again_label = if entry.is_none() {
            "Erneut veröffentlichen"
        } else if matches!(status, Some(ChangeStatus::Failed(_))) {
            "Nochmals versuchen"
        } else {
            "Änderungen veröffentlichen"
        };
        let again = (meal.published.is_some()
            && ready
            && (entry.is_none() || matches!(status, Some(ChangeStatus::Pending | ChangeStatus::Failed(_)))))
        .then(|| view! {
            <button type="button" class="button" disabled=!can_publish on:click=publish>{busy_label(again_label)}</button>
        });
        let withdraw_button = meal.published.is_some().then(|| {
            let disabled = busy.get() || !ready || status == Some(ChangeStatus::Publishing);
            view! { <button type="button" class="button button--ghost" disabled=disabled on:click=withdraw>"Zurückziehen"</button> }
        });
        Some(view! {
            <div class="public-panel">
                <p><strong>"Für andere Haushalte:"</strong> " " {text}</p>
                <div class="button-row">{first}{again}{withdraw_button}</div>
                {move || error.get().map(|e| view! { <p class="banner banner--error" role="alert">{e}</p> })}
            </div>
        })
    };
    view.into_any()
}
