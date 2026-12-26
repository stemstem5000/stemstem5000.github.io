//! The recipes all households with a public key published, as the shared mode
//! shows them, and publishing the household's own meals.

use std::collections::HashMap;
use std::rc::Rc;

use leptos::prelude::*;
use leptos::task::spawn_local;
use mahlzeiten_core::storage::Crypto;
use mahlzeiten_core::storage::public_recipes::{
    ListedRecipe, RecipePhotos, ensure_signing_key, first_public_key, list_recipes, public_files, publish_recipe,
    rename_author, withdraw_recipe,
};
use mahlzeiten_core::{Meal, Publication, changed_since_published, update_meal};
use serde::{Deserialize, Serialize};
use spaces_core::Space as Household;
use spaces_core::space::listed_names;
use web_sys::CryptoKey;

use crate::browser::{compare_names, now_iso};
use crate::device::{load_key_pins, load_public_list, store_key_pin, store_public_list};
use crate::plan_ctx::PlanCtx;
use recipe_web::photos::{PhotoSource, mark_public, prefetch_photos, warm_cached_photos};
use spaces_web::store::Store;
use spaces_web::web_crypto::WebCrypto;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct PublicEntry {
    pub listed: ListedRecipe,
    /// The household's name: as signed in its recipes, else as known on this device or listed in its file.
    pub author: String,
    pub own: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub enum PublicState {
    Loading,
    Ready { entries: Vec<PublicEntry>, rejected: usize },
    Error(String),
}

/// For a published meal that was changed: whether the changes are out yet.
#[derive(Clone, Debug, PartialEq)]
pub enum ChangeStatus {
    Pending,
    Publishing,
    Failed(String),
}

#[derive(Clone, Copy)]
pub struct PublicRecipes {
    household_id: StoredValue<String>,
    pub state: RwSignal<PublicState>,
    /// Why the list shown could not be checked again.
    pub outdated: RwSignal<Option<String>>,
    labels: RwSignal<HashMap<String, String>>,
    round: RwSignal<u32>,
    sign_key: StoredValue<Option<CryptoKey>, LocalStorage>,
    store: StoredValue<Rc<Store>, LocalStorage>,
    household: StoredValue<Household<CryptoKey>, LocalStorage>,
    photos: StoredValue<PhotoSource, LocalStorage>,
    plan: PlanCtx,
    /// The meal whose changes are being published.
    busy: RwSignal<Option<String>>,
    /// A failed attempt per meal, shown until the meal changes again.
    failures: RwSignal<HashMap<String, (String, String)>>,
    /// The spaces of this device, for the names of their recipes' authors.
    spaces: Option<spaces_web::state::Spaces>,
    /// The household's current name, signed into its recipes.
    name: RwSignal<String>,
    /// Recipes are being published again under a new name.
    renaming: StoredValue<bool>,
}

/// The listing as kept on this device: shown at once, then checked again.
#[derive(Serialize, Deserialize)]
struct KeptListing {
    entries: Vec<PublicEntry>,
    rejected: usize,
    labels: HashMap<String, String>,
}

/// The last listing of this device, with `own` set for the open household.
fn kept_listing(own: &str) -> Option<KeptListing> {
    let mut kept: KeptListing = serde_json::from_str(&load_public_list()?).ok()?;
    for entry in &mut kept.entries {
        entry.own = entry.listed.public.recipe.household_id == own;
    }
    Some(kept)
}

/// All photos of these recipes are public, so they are looked for there first.
fn mark_photos(entries: &[PublicEntry]) {
    mark_public(entries.iter().flat_map(|e| {
        let recipe = &e.listed.public.recipe;
        recipe.photo_id.iter().chain(&recipe.ingredient_photos).chain(&recipe.recipe_photos).cloned()
    }));
}

/// Each household's key: the one this device saw first, otherwise the first one stored in the repository.
async fn trusted_keys(store: &Store, household_ids: &[String]) -> HashMap<String, CryptoKey> {
    let pins = load_key_pins();
    let keys = household_ids.iter().map(|id| {
        let pin = pins.get(id).cloned();
        async move {
            let jwk = match pin {
                Some(jwk) => jwk,
                None => {
                    let jwk = first_public_key(store, id).await.ok().flatten()?;
                    store_key_pin(id, &jwk);
                    jwk
                }
            };
            Some((id.clone(), WebCrypto.import_verify_key(&jwk).await.ok()?))
        }
    });
    futures_util::future::join_all(keys).await.into_iter().flatten().collect()
}

/// What was published of a meal; a failed attempt is shown until this changes.
fn content_key(meal: &Meal) -> String {
    serde_json::json!([
        meal.name.trim(),
        meal.effort,
        meal.category,
        meal.tags,
        meal.ingredients,
        meal.recipe,
        meal.photo_id,
        meal.ingredient_photos,
        meal.recipe_photos
    ])
    .to_string()
}

impl PublicRecipes {
    pub fn new(
        store: Rc<Store>,
        household: Household<CryptoKey>,
        photos: PhotoSource,
        plan: PlanCtx,
        name: RwSignal<String>,
    ) -> Self {
        // What this device listed last time shows at once; the list is then checked again.
        let kept = kept_listing(&household.id);
        // The photos come from this device's cache too, before a list is first opened.
        let mut photo_ids: Vec<String> =
            plan.plan.with_untracked(|b| b.meals.iter().filter_map(|r| r.photo_id.clone()).collect());
        if let Some(k) = &kept {
            mark_photos(&k.entries);
            photo_ids.extend(k.entries.iter().filter_map(|e| e.listed.public.recipe.photo_id.clone()));
        }
        warm_cached_photos(photo_ids);
        let (state, labels) = match kept {
            Some(k) => (PublicState::Ready { entries: k.entries, rejected: k.rejected }, k.labels),
            None => (PublicState::Loading, HashMap::new()),
        };
        let api = PublicRecipes {
            household_id: StoredValue::new(household.id.clone()),
            state: RwSignal::new(state),
            outdated: RwSignal::new(None),
            labels: RwSignal::new(labels),
            round: RwSignal::new(0),
            sign_key: StoredValue::new_local(None),
            store: StoredValue::new_local(store),
            household: StoredValue::new_local(household),
            photos: StoredValue::new_local(photos),
            plan,
            busy: RwSignal::new(None),
            failures: RwSignal::new(HashMap::new()),
            spaces: use_context::<spaces_web::state::Spaces>(),
            name,
            renaming: StoredValue::new(false),
        };
        Effect::new(move |_| {
            api.round.track();
            api.load();
        });
        // Own recipes follow the household's name: published before names were signed in, or renamed since.
        Effect::new(move |_| {
            let name = api.name.get().trim().to_owned();
            let stale: Vec<ListedRecipe> = match &*api.state.read() {
                PublicState::Ready { entries, .. } => entries
                    .iter()
                    .filter(|e| e.own && e.listed.public.author != name)
                    .map(|e| e.listed.clone())
                    .collect(),
                _ => return,
            };
            if name.is_empty() || stale.is_empty() || api.renaming.get_value() {
                return;
            }
            api.renaming.set_value(true);
            spawn_local(async move {
                let renamed = async {
                    let key = api.sign_key().await?;
                    let store = api.store.get_value();
                    for listed in &stale {
                        rename_author(&*store, &WebCrypto, &key, listed, &name, &now_iso())
                            .await
                            .map_err(|e| e.to_string())?;
                    }
                    Ok::<_, String>(())
                }
                .await;
                api.renaming.set_value(false);
                // On failure, the next load (or rename) tries again.
                if renamed.is_ok() {
                    api.reload();
                }
            });
        });
        api
    }

    /// The household's signing key, created on first use.
    async fn sign_key(self) -> Result<CryptoKey, String> {
        if let Some(key) = self.sign_key.get_value() {
            return Ok(key);
        }
        let store = self.store.get_value();
        let household = self.household.get_value();
        let key = ensure_signing_key(&*store, &WebCrypto, &household).await.map_err(|e| e.to_string())?;
        self.sign_key.set_value(Some(key.clone()));
        Ok(key)
    }

    pub fn household_id(&self) -> String {
        self.household_id.get_value()
    }

    /// Without a connection, what was listed last stays.
    fn load_failed(self, message: String) {
        if self.state.with_untracked(|s| matches!(s, PublicState::Ready { .. })) {
            self.outdated.set(Some(message));
        } else {
            self.state.set(PublicState::Error(message));
        }
    }

    fn load(self) {
        if !matches!(self.state.get_untracked(), PublicState::Ready { .. }) {
            self.state.set(PublicState::Loading);
        }
        let round = self.round.get_untracked();
        spawn_local(async move {
            let result = self.check_listing().await;
            // Closed, or loading again already: that one knows better.
            if self.round.try_get_untracked() != Some(round) {
                return;
            }
            match result {
                Ok(kept) => self.show_listing(kept),
                Err(error) => self.load_failed(error),
            }
        });
    }

    /// The published recipes as they are now; those already listed in the same version are not read again.
    async fn check_listing(self) -> Result<KeptListing, String> {
        let store = self.store.get_value();
        let own = self.household_id();
        let known: Vec<ListedRecipe> = self.state.with_untracked(|s| match s {
            PublicState::Ready { entries, .. } => entries.iter().map(|e| e.listed.clone()).collect(),
            _ => vec![],
        });
        let mut labels = self.labels.get_untracked();
        if let Some(spaces) = self.spaces {
            labels.extend(spaces.all().into_iter().filter(|k| !k.label.is_empty()).map(|k| (k.id, k.label)));
        }
        // Whose names may be shown: the authors of the meals taken over, and of what is listed below.
        let mut authors: Vec<String> = self
            .plan
            .plan
            .with_untracked(|b| b.meals.iter().filter_map(|r| Some(r.source.as_ref()?.household_id.clone())).collect());

        // Every household with a public key may publish (everyone here got access from the admin).
        let files = public_files(&*store).await.map_err(|e| e.to_string())?;
        let keys = trusted_keys(&store, &files.publishers).await;
        let listing = list_recipes(&*store, &WebCrypto, &files, &keys, &known).await.map_err(|e| e.to_string())?;

        // Recipes carry their author's name. Only for those without one, the name in plain text in the household's file is read.
        let signed = |id: &String| {
            listing.recipes.iter().any(|l| l.public.recipe.household_id == *id && !l.public.author.is_empty())
        };
        authors.extend(
            listing.recipes.iter().filter(|l| l.public.author.is_empty()).map(|l| l.public.recipe.household_id.clone()),
        );
        authors.retain(|id| !labels.contains_key(id) && !signed(id));
        authors.sort();
        authors.dedup();
        labels.extend(listed_names(&*store, &authors).await.unwrap_or_default());

        let mut entries: Vec<PublicEntry> = listing
            .recipes
            .into_iter()
            .map(|listed| {
                let id = &listed.public.recipe.household_id;
                let signed = &listed.public.author;
                PublicEntry {
                    author: if signed.is_empty() {
                        labels.get(id).cloned().unwrap_or_else(|| "einem anderen Haushalt".into())
                    } else {
                        signed.clone()
                    },
                    own: *id == own,
                    listed,
                }
            })
            .collect();
        entries.sort_by(|a, b| compare_names(&a.listed.public.recipe.name, &b.listed.public.recipe.name));
        Ok(KeptListing { entries, rejected: listing.rejected, labels })
    }

    fn show_listing(self, kept: KeptListing) {
        if let Ok(json) = serde_json::to_string(&kept) {
            store_public_list(&json);
        }
        mark_photos(&kept.entries);
        // Photos not on this device yet, the own meals first.
        let mut photo_ids: Vec<String> =
            self.plan.plan.with_untracked(|b| b.meals.iter().filter_map(|r| r.photo_id.clone()).collect());
        photo_ids.extend(kept.entries.iter().filter_map(|e| e.listed.public.recipe.photo_id.clone()));
        prefetch_photos(self.photos.get_value(), photo_ids);

        self.outdated.set(None);
        let changed = self.state.with_untracked(|s| {
            !matches!(s, PublicState::Ready { entries, rejected } if *entries == kept.entries && *rejected == kept.rejected)
        });
        self.labels.set(kept.labels);
        if changed {
            self.state.set(PublicState::Ready { entries: kept.entries, rejected: kept.rejected });
        }
    }

    pub fn reload(&self) {
        self.round.update(|r| *r += 1);
    }

    /// The household's name: as signed in its recipes, else as known on this device or listed in its file.
    pub fn author_of(&self, household_id: &str) -> String {
        let signed = self.state.with(|s| match s {
            PublicState::Ready { entries, .. } => entries
                .iter()
                .find(|e| e.listed.public.recipe.household_id == household_id && !e.listed.public.author.is_empty())
                .map(|e| e.listed.public.author.clone()),
            _ => None,
        });
        signed
            .or_else(|| self.labels.with(|l| l.get(household_id).cloned()))
            .unwrap_or_else(|| "einem anderen Haushalt".into())
    }

    pub fn is_ready(&self) -> bool {
        self.state.with(|s| matches!(s, PublicState::Ready { .. }))
    }

    /// The published recipe; None while loading or if it is gone.
    pub fn find(&self, household_id: &str, recipe_id: &str) -> Option<PublicEntry> {
        self.state.with(|s| match s {
            PublicState::Ready { entries, .. } => entries
                .iter()
                .find(|e| {
                    e.listed.public.recipe.household_id == household_id && e.listed.public.recipe.recipe_id == recipe_id
                })
                .cloned(),
            _ => None,
        })
    }

    fn find_untracked(&self, household_id: &str, recipe_id: &str) -> Option<PublicEntry> {
        untrack(|| self.find(household_id, recipe_id))
    }

    /// Publishes the meal or a new version of it; returns what to remember in the meal.
    pub async fn publish(self, meal: Meal) -> Result<Publication, String> {
        if meal.source.is_some() {
            return Err("Ein übernommenes Rezept kann nicht veröffentlicht werden.".into());
        }
        let store = self.store.get_value();
        let household = self.household.get_value();
        let key = self.sign_key().await?;
        let source = self.photos.get_value();
        let load = async |id: &String| {
            source
                .load(id)
                .await?
                .ok_or_else(|| "Ein Foto des Rezepts konnte nicht geladen werden. Versuche es nochmals.".to_owned())
        };
        let mut photos = RecipePhotos::default();
        if let Some(id) = &meal.photo_id {
            photos.main = Some(load(id).await?);
        }
        for id in &meal.ingredient_photos {
            photos.ingredients.push(load(id).await?);
        }
        for id in &meal.recipe_photos {
            photos.recipe.push(load(id).await?);
        }
        let previous = meal.published.as_ref().and_then(|p| self.find_untracked(&household.id, &p.recipe_id));
        let listed = publish_recipe(
            &*store,
            &WebCrypto,
            &household.id,
            &key,
            &meal,
            &photos,
            previous.as_ref().map(|p| &p.listed),
            &self.name.get_untracked(),
            &now_iso(),
        )
        .await
        .map_err(|e| e.to_string())?;
        // Shown at once, so the meal does not count as changed until the list is loaded again.
        let recipe_id = listed.public.recipe.recipe_id.clone();
        let author = listed.public.author.clone();
        let entry = PublicEntry { author, own: true, listed };
        self.state.update(|s| {
            if let PublicState::Ready { entries, .. } = s {
                entries.retain(|e| !(e.own && e.listed.public.recipe.recipe_id == recipe_id));
                entries.push(entry);
            }
        });
        self.reload();
        Ok(Publication {
            recipe_id,
            photo_id: meal.photo_id,
            ingredient_photos: meal.ingredient_photos,
            recipe_photos: meal.recipe_photos,
        })
    }

    pub async fn withdraw(self, meal: Meal) -> Result<(), String> {
        let own = self.household_id();
        let entry = meal.published.as_ref().and_then(|p| self.find_untracked(&own, &p.recipe_id));
        if let Some(entry) = &entry {
            withdraw_recipe(&*self.store.get_value(), &entry.listed).await.map_err(|e| e.to_string())?;
        }
        self.state.update(|s| {
            if let PublicState::Ready { entries, .. } = s {
                entries.retain(|e| Some(e) != entry.as_ref());
            }
        });
        self.reload();
        Ok(())
    }

    fn changed(&self, meal: &Meal) -> bool {
        if meal.source.is_some() {
            return false;
        }
        let Some(published) = &meal.published else { return false };
        self.find(&self.household_id(), &published.recipe_id)
            .is_some_and(|entry| changed_since_published(meal, &entry.listed.public.recipe))
    }

    /// For a published meal that was changed: whether the changes are out yet.
    pub fn change_status(&self, meal_id: &str) -> Option<ChangeStatus> {
        if self.busy.with(|b| b.as_deref() == Some(meal_id)) {
            return Some(ChangeStatus::Publishing);
        }
        let meal = self.plan.plan.with(|p| p.meal(meal_id).cloned())?;
        if !self.changed(&meal) {
            return None;
        }
        let failure = self.failures.with(|f| f.get(meal_id).cloned());
        match failure {
            Some((key, message)) if key == content_key(&meal) => Some(ChangeStatus::Failed(message)),
            _ => Some(ChangeStatus::Pending),
        }
    }

    /// Publishes the changes of a published meal, if it has any; called when its editor is closed.
    pub fn publish_changes(&self, meal_id: &str) {
        let api = *self;
        let Some(meal) = self.plan.plan.with_untracked(|p| p.meal(meal_id).cloned()) else { return };
        if !untrack(|| api.changed(&meal)) || self.busy.with_untracked(Option::is_some) {
            return;
        }
        let fail = move |meal: &Meal, message: String| {
            api.failures.update(|f| {
                f.insert(meal.id.clone(), (content_key(meal), message));
            });
        };
        if !self.plan.is_valid_untracked() || meal.name.trim().is_empty() {
            fail(&meal, "Veröffentlicht wird erst, wenn alle Eingaben gültig sind.".into());
            return;
        }
        self.busy.set(Some(meal.id.clone()));
        spawn_local(async move {
            match api.publish(meal.clone()).await {
                Ok(published) => api.plan.edit(|p| update_meal(p, &meal.id, |m| m.published = Some(published))),
                Err(message) => fail(&meal, message),
            }
            api.busy.set(None);
        });
    }
}
