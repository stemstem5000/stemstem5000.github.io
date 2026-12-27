//! What all recipe books published: taking a recipe over keeps it linked to
//! its author, a copy is the book's own. Plus publishing the own recipes.

use backen_core::recipe_text::card_excerpt;
use backen_core::{
    CATEGORIES, Recipe, RecipeBook, SharedRecipe, detach_recipe, import_recipe, imported_recipe, update_recipe,
};
use leptos::prelude::*;
use leptos::task::spawn_local;
use recipes::shopping_link::ToShopping;
use spaces_core::lang::tr;
use spaces_core::trf;
use spaces_web::components::card_size::{CardSizeButton, LargeCards};
use spaces_web::components::handover::use_handover;
use take_over::send::ToListButton;

use super::parts::{CloseButton, FavoriteButton, Modal, RecipePhoto, RecipeView, excerpt_or_photos};
use super::recipe_list::{Filter, FilterChips, nothing_found};
use crate::book_ctx::use_book;
use crate::browser::{compare_names, confirm, search_text};
use crate::public_api::{ChangeStatus, PublicEntry, PublicRecipes, PublicState};

/// A published recipe shown like an own one, for the photo and its symbol.
fn as_recipe(shared: &SharedRecipe) -> Recipe {
    let mut recipe = backen_core::create_recipe(&shared.name, shared.category);
    recipe.photo_id = shared.photo_id.clone();
    recipe.tags = shared.tags.clone();
    recipe
}

fn matches(entry: &PublicEntry, query: &str) -> bool {
    let q = search_text(query.trim());
    if q.is_empty() {
        return true;
    }
    let r = &entry.listed.public.recipe;
    [&r.name, &entry.author, &r.ingredients, &r.recipe, &r.yields]
        .into_iter()
        .chain(r.tags.iter())
        .any(|text| search_text(text).contains(&q))
}

/// What this book has of a published recipe: its own original, or the linked one.
fn here<'a>(book: &'a RecipeBook, entry: &PublicEntry) -> Option<&'a Recipe> {
    let recipe = &entry.listed.public.recipe;
    if entry.own {
        book.recipes.iter().find(|r| r.published.as_ref().is_some_and(|p| p.recipe_id == recipe.recipe_id))
    } else {
        imported_recipe(book, &recipe.space_id, &recipe.recipe_id)
    }
}

/// How the published recipes are listed.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Order {
    Newest,
    Name,
    Author,
    Category,
}

impl Order {
    fn all() -> [(Order, &'static str, &'static str); 4] {
        [
            (Order::Newest, "newest", tr("neueste zuerst", "newest first")),
            (Order::Name, "name", tr("nach Name", "by name")),
            (Order::Author, "author", tr("nach Rezeptbuch", "by recipe book")),
            (Order::Category, "category", tr("nach Kategorie", "by category")),
        ]
    }

    fn sort(self, entries: &mut [PublicEntry]) {
        fn recipe(e: &PublicEntry) -> &SharedRecipe {
            &e.listed.public.recipe
        }
        let by_name = |a: &PublicEntry, b: &PublicEntry| compare_names(&recipe(a).name, &recipe(b).name);
        let rank = |e: &PublicEntry| CATEGORIES.iter().position(|c| *c == recipe(e).category);
        match self {
            Order::Newest => entries.sort_by(|a, b| b.listed.public.published_at.cmp(&a.listed.public.published_at)),
            Order::Name => entries.sort_by(by_name),
            Order::Author => entries.sort_by(|a, b| compare_names(&a.author, &b.author).then_with(|| by_name(a, b))),
            Order::Category => entries.sort_by(|a, b| rank(a).cmp(&rank(b)).then_with(|| by_name(a, b))),
        }
    }
}

/// The published recipes of all books.
#[component]
pub fn PublicRecipeList(
    #[prop(into)] on_taken: Callback<String>,
    /// Open an own published recipe in the editor (by its id here).
    #[prop(into)]
    on_edit: Callback<String>,
) -> impl IntoView {
    let ctx = use_book();
    let large = expect_context::<LargeCards>();
    let api = expect_context::<PublicRecipes>();
    let query = RwSignal::new(String::new());
    let order = RwSignal::new(Order::Newest);
    let filter = RwSignal::new(Filter::All);
    let used_categories = Memo::new(move |_| match &*api.state.read() {
        PublicState::Ready { entries, .. } => CATEGORIES
            .into_iter()
            .filter(|c| entries.iter().any(|e| e.listed.public.recipe.category == *c))
            .collect::<Vec<_>>(),
        _ => vec![],
    });
    let open = RwSignal::new(None::<(String, String)>);

    let copy = move |entry: PublicEntry| {
        let shared = entry.listed.public.recipe;
        let mut id = String::new();
        ctx.edit(|b| id = import_recipe(b, &shared, true));
        open.set(None);
        on_taken.run(id);
    };

    let card = move |entry: PublicEntry| {
        let shared = entry.listed.public.recipe.clone();
        let key = (shared.space_id.clone(), shared.recipe_id.clone());
        let favorite = {
            let entry = entry.clone();
            move || ctx.book.with(|b| here(b, &entry).is_some_and(Recipe::is_favorite))
        };
        let excerpt = excerpt_or_photos(card_excerpt(&shared.ingredients, &shared.recipe), shared.has_page_photos());
        let tags = (!shared.tags.is_empty()).then(|| {
            let tags = shared.tags.iter().map(|t| view! { <span class="tag">{t.clone()}</span> }).collect_view();
            view! { <span class="meal-card__tags">{tags}</span> }
        });
        let photo = Signal::stored(Some(as_recipe(&shared)));
        let yields = shared.yields.trim().to_owned();
        let oven = shared.oven.trim().to_owned();
        view! {
            <li>
                <button type="button" class="meal-card" on:click=move |_| open.set(Some(key.clone()))>
                    <RecipePhoto of=photo class="meal-card__photo">
                        <span class="meal-card__badges">
                            {entry.own.then(|| view! { <span class="badge">{tr("eigenes", "own")}</span> })}
                            <Show when=favorite.clone()><span class="badge badge--favorite" title=tr("Favorit", "Favourite")>"★"</span></Show>
                        </span>
                    </RecipePhoto>
                    <span class="meal-card__body">
                        <span class="meal-card__name">{shared.name.clone()}</span>
                        <span class="meal-card__meta">
                            <span title=tr("Kategorie", "Category")>{shared.category.label()}</span>
                            {(!yields.is_empty()).then(|| view! { <span title=tr("Menge / Form", "Amount / tin")>"◯ " {yields}</span> })}
                            {(!oven.is_empty()).then(|| view! { <span title=tr("Backen", "Baking")>"🔥 " {oven}</span> })}
                            <span title=tr("Rezept aus", "Recipe from")>"📖 " {entry.author.clone()}</span>
                        </span>
                        {tags}
                        {if excerpt.is_empty() {
                            view! { <span class="meal-card__recipe meal-card__recipe--empty">{tr("Ohne Rezepttext", "No recipe text")}</span> }.into_any()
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
        PublicState::Loading => view! { <p class="muted">{tr("Lade veröffentlichte Rezepte …", "Loading published recipes …")}</p> }.into_any(),
        PublicState::Error(message) => view! {
            <div class="stack">
                <p class="banner banner--error" role="alert">{message}</p>
                <div><button type="button" class="button" on:click=move |_| api.reload()>{tr("Erneut versuchen", "Try again")}</button></div>
            </div>
        }
        .into_any(),
        PublicState::Ready { entries, rejected } => {
            let total = entries.len();
            let mut shown: Vec<PublicEntry> = entries
                .into_iter()
                .filter(|e| match filter.get() {
                    Filter::Category(category) => e.listed.public.recipe.category == category,
                    _ => true,
                })
                .filter(|e| query.with(|q| matches(e, q)))
                .collect();
            order.get().sort(&mut shown);
            let list = if total == 0 {
                view! { <p class="empty">{tr("Noch keine veröffentlichten Rezepte. Öffne eines eurer Rezepte und wähle «Veröffentlichen».", "No published recipes yet. Open one of your recipes and choose “Publish”.")}</p> }.into_any()
            } else if shown.is_empty() {
                view! { <p class="empty">{nothing_found(&query.get_untracked())}</p> }.into_any()
            } else {
                view! { <ul class="meal-grid" class:meal-grid--large=move || large.get()>{shown.into_iter().map(card).collect_view()}</ul> }.into_any()
            };
            let rejected_note = (rejected > 0).then(|| {
                let text = if rejected == 1 {
                    tr("Eine Datei wird nicht angezeigt: Sie stammt nicht vom angegebenen Rezeptbuch oder wurde danach von jemand anderem verändert.", "One file is not shown: it is not from the recipe book it names, or somebody else changed it afterwards.").to_owned()
                } else {
                    trf!("{rejected} Dateien werden nicht angezeigt: Sie stammen nicht vom angegebenen Rezeptbuch oder wurden danach von jemand anderem verändert.", "{rejected} files are not shown: they are not from the recipe book they name, or somebody else changed them afterwards.")
                };
                view! { <p class="muted">{text}</p> }
            });
            view! {
                <div class="meal-toolbar">
                    <div class="meal-toolbar__filters">
                        <input type="search" placeholder=tr("Suchen", "Search") aria-label=tr("Veröffentlichte Rezepte suchen", "Search published recipes")
                            prop:value=move || query.get() on:input=move |ev| query.set(event_target_value(&ev)) />
                        <select aria-label=tr("Sortieren", "Sort") on:change=move |ev| {
                            let value = event_target_value(&ev);
                            if let Some((o, _, _)) = Order::all().into_iter().find(|(_, v, _)| *v == value) {
                                order.set(o);
                            }
                        }>
                            {Order::all().into_iter().map(|(o, value, label)| view! {
                                <option value=value selected=move || order.get() == o>{label}</option>
                            }).collect_view()}
                        </select>
                        <button type="button" class="button button--ghost button--icon" on:click=move |_| api.reload()
                            title=tr("Veröffentlichte Rezepte neu laden", "Reload published recipes") aria-label=tr("Veröffentlichte Rezepte neu laden", "Reload published recipes")>"↻"</button>
                        <CardSizeButton />
                    </div>
                </div>
                <FilterChips used=used_categories filter />
                {move || api.outdated.get().map(|reason| view! {
                    <p class="muted" role="status">{tr("Das ist der letzte Stand auf diesem Gerät. ", "This is the last state on this device. ")} {reason}</p>
                })}
                {list}
                {rejected_note}
            }
            .into_any()
        }
    }
    };

    let detail = move || {
        let (space_id, recipe_id) = open.get()?;
        let entry = api.find(&space_id, &recipe_id)?;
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
    let ctx = use_book();
    let shared = entry.listed.public.recipe.clone();
    let author = if entry.own { trf!("{} (eures)", "{} (yours)", entry.author) } else { entry.author.clone() };
    let note = {
        let entry = entry.clone();
        move || {
            if entry.own {
                tr(
                    "Das ist euer Rezept. Änderungen werden mit «Fertig» im Bearbeiten für alle veröffentlicht.",
                    "This is your recipe. When you edit it, “Done” publishes the changes for everybody.",
                )
                .to_owned()
            } else if ctx.book.with(|b| here(b, &entry).is_some_and(Recipe::is_favorite)) {
                tr("In euren Favoriten: Neue Versionen kommen von selbst. Eine Notiz dazu könnt ihr unter «Favoriten» erfassen.", "In your favourites: new versions arrive by themselves. You can add a note under “Favourites”.")
                    .to_owned()
            } else {
                trf!(
                    "Mit dem Stern kommt es in eure Favoriten. Ändern kann es nur «{}»; neue Versionen kommen von selbst. \
                     «Als Kopie» macht ein eigenes Rezept daraus, das ihr frei bearbeiten könnt.",
                    "The star adds it to your favourites. Only “{}” can change it; new versions arrive by themselves. “As a copy” makes it your own recipe, which you can edit freely.",
                    entry.author
                )
            }
        }
    };
    let tags = shared.tags.iter().map(|t| view! { <span class="tag">{t.clone()}</span> }).collect_view();
    // The own recipe this was published from, to change it right here.
    let own_id = entry.own.then(|| ctx.book.with_untracked(|b| here(b, &entry).map(|r| r.id.clone()))).flatten();
    let favorite = {
        let entry = entry.clone();
        Signal::derive(move || ctx.book.with(|b| here(b, &entry).is_some_and(Recipe::is_favorite)))
    };
    let toggle_favorite = {
        let entry = entry.clone();
        Callback::new(move |()| {
            let on = !favorite.get_untracked();
            ctx.edit(|b| match here(b, &entry).map(|r| r.id.clone()) {
                Some(id) => update_recipe(b, &id, |r| r.set_favorite(on)),
                None if !entry.own => {
                    import_recipe(b, &entry.listed.public.recipe, false);
                }
                None => {}
            });
        })
    };
    // An own one whose original is gone here has nothing to put the star on.
    let has_star = !entry.own || own_id.is_some();
    let own = entry.own;
    let to_list = use_handover().filter(|_| !shared.ingredients.trim().is_empty()).map(|handover| {
        let (space, id) = (shared.space_id.clone(), shared.recipe_id.clone());
        let what = ToShopping::Published { app: "baking".into(), space, id };
        view! { <ToListButton what handover label=tr("Auf die Einkaufsliste", "To the shopping list") /> }
    });
    let photo = Signal::stored(Some(as_recipe(&shared)));
    view! {
        <Modal label=shared.name.clone() on_close>
            <RecipePhoto of=photo class="meal-detail__photo" />
            <CloseButton label=tr("Schliessen", "Close") on_close />
            <div class="meal-detail">
                <div class="meal-detail__head">
                    <h2>{shared.name.clone()}</h2>
                    {has_star.then(|| view! { <FavoriteButton on=favorite on_toggle=toggle_favorite /> })}
                </div>
                <p class="meal-detail__meta">
                    <span>{shared.category.emoji()} " " {shared.category.label()}</span>
                    {(!shared.yields.trim().is_empty()).then(|| view! { <span>"◯ " {shared.yields.clone()}</span> })}
                    {(!shared.oven.trim().is_empty()).then(|| view! { <span>"🔥 " {shared.oven.clone()}</span> })}
                    <span>"📖 " {author}</span>
                    {tags}
                </p>
                <div class="button-row">
                    {own_id.map(|id| view! {
                        <button type="button" class="button button--primary" on:click=move |_| on_edit.run(id.clone())>{tr("Bearbeiten", "Edit")}</button>
                    })}
                    {to_list}
                </div>
                <RecipeView ingredients=shared.ingredients.clone() recipe=shared.recipe.clone()
                ingredient_photos=shared.ingredient_photos.clone() recipe_photos=shared.recipe_photos.clone() empty=tr("Ohne Rezepttext.", "No recipe text.") />
                <p class="muted">{note}</p>
                <div class="modal__actions">
                    <Show when=move || !own && !favorite.get()>
                        <button type="button" class="button button--primary" on:click=move |_| toggle_favorite.run(())>{tr("☆ Zu den Favoriten", "☆ Add to favourites")}</button>
                    </Show>
                    {(!own).then(|| view! {
                        <button type="button" class="button" on:click=move |_| copy(entry.clone())>{tr("Als Kopie übernehmen", "Take as a copy")}</button>
                    })}
                </div>
            </div>
        </Modal>
    }
}

/// For a recipe taken over from another book: where it comes from, and turning it into an own copy.
#[component]
pub fn SourceNote(#[prop(into)] recipe: Signal<Option<Recipe>>) -> impl IntoView {
    let ctx = use_book();
    let api = use_context::<PublicRecipes>();
    move || {
        let recipe = recipe.get()?;
        let source = recipe.source.clone()?;
        let author = api.map_or_else(
            || tr("einem anderen Rezeptbuch", "another recipe book").to_owned(),
            |a| a.author_of(&source.space_id),
        );
        let gone = api.is_some_and(|a| a.is_ready() && a.find(&source.space_id, &source.recipe_id).is_none());
        let text = if gone {
            tr(
                "Es ist nicht mehr veröffentlicht; ihr behaltet die letzte Version.",
                "It is no longer published; you keep the last version.",
            )
        } else {
            tr(
                "Das Rezept selbst kann nur dieses Rezeptbuch ändern. Notiz und «zuletzt gebacken» gehören euch.",
                "Only that recipe book can change the recipe itself. The note and “last baked” are yours.",
            )
        };
        let copy = {
            let author = author.clone();
            move |_| {
                let message = trf!(
                    "«{}» in ein eigenes Rezept umwandeln? Ihr könnt es dann frei bearbeiten; Änderungen aus «{author}» kommen nicht mehr an.",
                    "Turn “{}” into your own recipe? You can then edit it freely; changes from “{author}” no longer arrive.",
                    recipe.name
                );
                if confirm(&message) {
                    ctx.edit(|b| detach_recipe(b, &recipe.id));
                }
            }
        };
        Some(view! {
            <div class="public-panel">
                <p><strong>{tr("Rezept aus «", "Recipe from “")} {author} {tr("».", "”.")}</strong> " " {text}</p>
                <button type="button" class="button" on:click=copy>{tr("In eigenes Rezept umwandeln", "Turn into your own recipe")}</button>
            </div>
        })
    }
}

/// For an own recipe in the online mode: publishing it for the others, updating or withdrawing it.
#[component]
pub fn PublishPanel(#[prop(into)] recipe: Signal<Option<Recipe>>) -> impl IntoView {
    let ctx = use_book();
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
        let Some(recipe) = recipe.get_untracked() else { return };
        run(Box::pin(async move {
            let published = api.publish(recipe.clone()).await?;
            ctx.edit(|b| update_recipe(b, &recipe.id, |r| r.published = Some(published)));
            Ok(())
        }));
    };
    let withdraw = move |_| {
        let Some(recipe) = recipe.get_untracked() else { return };
        let message = trf!(
            "«{}» nicht mehr veröffentlichen? Wer es in den Favoriten hat, behält die letzte Version.",
            "Stop publishing “{}”? Those who have it in their favourites keep the last version.",
            recipe.name
        );
        if !confirm(&message) {
            return;
        }
        run(Box::pin(async move {
            api.withdraw(recipe.clone()).await?;
            ctx.edit(|b| update_recipe(b, &recipe.id, |r| r.published = None));
            Ok(())
        }));
    };

    let view = move || {
        let recipe = recipe.get().filter(|r| r.source.is_none())?;
        let ready = api.is_ready();
        let entry = recipe.published.as_ref().and_then(|p| api.find(&api.space_id(), &p.recipe_id));
        let status = api.change_status(&recipe.id);
        let can_publish = !recipe.name.trim().is_empty() && ready && !busy.get();
        let text = if recipe.published.is_none() {
            tr("Nur für euch. Veröffentlicht sehen es alle mit Zugang zur App und können es zu ihren Favoriten nehmen oder kopieren; ändern könnt es nur ihr. Spätere Änderungen werden mit «Fertig» im Bearbeiten veröffentlicht. Favorit, Notiz und «zuletzt gebacken» bleiben privat.", "Only for you. Once published, everybody with access to the app sees it and can add it to their favourites or copy it; only you can change it. When you edit it later, “Done” publishes the changes. Favourite, note and “last baked” stay private.").to_owned()
        } else if !ready {
            tr("Veröffentlicht.", "Published.").to_owned()
        } else if entry.is_none() {
            tr(
                "Veröffentlicht, aber im Repository nicht mehr zu finden – vielleicht hat es jemand gelöscht.",
                "Published, but no longer found in the repository – maybe somebody deleted it.",
            )
            .to_owned()
        } else {
            match &status {
                _ if busy.get() => tr(
                    "Veröffentlicht. Die Änderungen werden gerade veröffentlicht …",
                    "Published. The changes are being published …",
                )
                .to_owned(),
                Some(ChangeStatus::Publishing) => tr(
                    "Veröffentlicht. Die Änderungen werden gerade veröffentlicht …",
                    "Published. The changes are being published …",
                )
                .to_owned(),
                Some(ChangeStatus::Failed(message)) => {
                    trf!(
                        "Veröffentlicht, aber die Änderungen konnten nicht veröffentlicht werden: {message}",
                        "Published, but the changes could not be published: {message}"
                    )
                }
                Some(ChangeStatus::Pending) => tr(
                    "Veröffentlicht. Seither geändert: die anderen sehen noch die alte Version.",
                    "Published. Changed since then: others still see the old version.",
                )
                .to_owned(),
                None => tr(
                    "Veröffentlicht und aktuell. Änderungen werden mit «Fertig» im Bearbeiten veröffentlicht.",
                    "Published and up to date. When you edit it, “Done” publishes the changes.",
                )
                .to_owned(),
            }
        };
        let busy_label = move |label: &'static str| {
            if busy.get() { tr("Wird veröffentlicht …", "Publishing …") } else { label }
        };
        let first = recipe.published.is_none().then(|| view! {
            <button type="button" class="button" disabled=!can_publish on:click=publish>{busy_label(tr("Veröffentlichen", "Publish"))}</button>
        });
        let again_label = if entry.is_none() {
            tr("Erneut veröffentlichen", "Publish again")
        } else if matches!(status, Some(ChangeStatus::Failed(_))) {
            tr("Nochmals versuchen", "Try again")
        } else {
            tr("Änderungen veröffentlichen", "Publish changes")
        };
        let again = (recipe.published.is_some()
            && ready
            && (entry.is_none() || matches!(status, Some(ChangeStatus::Pending | ChangeStatus::Failed(_)))))
        .then(|| view! {
            <button type="button" class="button" disabled=!can_publish on:click=publish>{busy_label(again_label)}</button>
        });
        let withdraw_button = recipe.published.is_some().then(|| {
            let disabled = busy.get() || !ready || status == Some(ChangeStatus::Publishing);
            view! { <button type="button" class="button button--ghost" disabled=disabled on:click=withdraw>{tr("Zurückziehen", "Withdraw")}</button> }
        });
        Some(view! {
            <div class="public-panel">
                <p><strong>{tr("Für alle anderen:", "For everybody else:")}</strong> " " {text}</p>
                <div class="button-row">{first}{again}{withdraw_button}</div>
                {move || error.get().map(|e| view! { <p class="banner banner--error" role="alert">{e}</p> })}
            </div>
        })
    };
    view.into_any()
}
