import { createContext, useCallback, useContext, useEffect, useMemo, useRef, useState } from 'react';
import { changedSincePublished, updateMeal, type Meal, type MealPlan, type Publication } from '../domain';
import type { DataStore } from '../storage/github';
import type { Household } from '../storage/householdSync';
import {
  ensureSigningKey,
  firstPublicKey,
  importVerifyKey,
  listRecipes,
  publishRecipe,
  withdrawRecipe,
  type ListedRecipe,
  type PublicJwk,
  type PublicRecipe,
} from '../storage/publicRecipes';
import type { RegistryEntry } from '../storage/registry';
import { loadKeyPins, storeKeyPin } from './device';
import { describeError } from './errors';
import type { PhotoSource } from './photos';

/** The recipes all households of the registry published, as the shared mode shows them. */

export interface PublicEntry extends ListedRecipe {
  /** The household's name from the registry. */
  author: string;
  own: boolean;
}

export type PublicState =
  | { kind: 'loading' }
  | { kind: 'ready'; entries: PublicEntry[]; rejected: number }
  | { kind: 'error'; message: string };

export interface PublicRecipesApi {
  householdId: string;
  state: PublicState;
  authorOf(householdId: string): string;
  /** The published recipe; undefined while loading or if it is gone. */
  find(householdId: string, recipeId: string): PublicEntry | undefined;
  reload(): void;
  /** Publishes the meal or a new version of it; returns what to remember in the meal. */
  publish(meal: Meal): Promise<Publication>;
  withdraw(meal: Meal): Promise<void>;
  /** Whether changes of a published meal are being published automatically. */
  autoStatus(mealId: string): AutoPublishStatus | undefined;
}

export type AutoPublishStatus =
  | { kind: 'waiting' }
  | { kind: 'publishing' }
  | { kind: 'failed'; message: string };

export const PublicRecipesContext = createContext<PublicRecipesApi | null>(null);

/** Null in the local mode, which has no shared recipes. */
export const usePublicRecipes = (): PublicRecipesApi | null => useContext(PublicRecipesContext);

/** Each household's key: the one this device saw first, otherwise the first one stored in the repository. */
const trustedKeys = async (store: DataStore, householdIds: string[]): Promise<Map<string, CryptoKey>> => {
  const pins = loadKeyPins();
  const keys = new Map<string, CryptoKey>();
  await Promise.all(householdIds.map(async (id) => {
    let jwk: PublicJwk | null = null;
    try {
      jwk = pins[id] ? JSON.parse(pins[id]) as PublicJwk : null;
    } catch {
      jwk = null;
    }
    if (jwk === null) {
      jwk = await firstPublicKey(store, id);
      if (jwk) storeKeyPin(id, JSON.stringify(jwk));
    }
    const key = jwk ? await importVerifyKey(jwk).catch(() => null) : null;
    if (key) keys.set(id, key);
  }));
  return keys;
};

export const usePublicRecipesSource = (
  store: DataStore,
  household: Household,
  households: RegistryEntry[],
  photos: PhotoSource,
): PublicRecipesApi => {
  const [state, setState] = useState<PublicState>({ kind: 'loading' });
  const [round, setRound] = useState(0);
  const signKey = useRef<Promise<CryptoKey> | null>(null);
  const latest = useRef(state);
  latest.current = state;

  const labels = useMemo(() => new Map(households.map((h) => [h.id, h.label])), [households]);
  const authorOf = useCallback((id: string) => labels.get(id) ?? 'einem anderen Haushalt', [labels]);

  useEffect(() => {
    let current = true;
    if (latest.current.kind !== 'ready') setState({ kind: 'loading' });
    (async () => {
      const keys = await trustedKeys(store, households.map((h) => h.id));
      const { recipes, rejected } = await listRecipes(store, keys);
      const entries = recipes
        .map((r) => ({ ...r, author: authorOf(r.recipe.householdId), own: r.recipe.householdId === household.id }))
        .sort((a, b) => a.recipe.name.localeCompare(b.recipe.name, 'de'));
      if (current) setState({ kind: 'ready', entries, rejected });
    })().catch((error: unknown) => {
      if (current) setState({ kind: 'error', message: describeError(error) });
    });
    return () => { current = false; };
  }, [store, household.id, households, authorOf, round]);

  const reload = useCallback(() => setRound((r) => r + 1), []);

  const find = useCallback((householdId: string, recipeId: string) => (state.kind === 'ready'
    ? state.entries.find((e) => e.recipe.householdId === householdId && e.recipe.recipeId === recipeId)
    : undefined), [state]);

  const publish = useCallback(async (meal: Meal): Promise<Publication> => {
    if (meal.source) throw new Error('Ein übernommenes Rezept kann nicht veröffentlicht werden.');
    signKey.current ??= ensureSigningKey(store, household);
    const key = await signKey.current.catch((error: unknown) => {
      signKey.current = null;
      throw error;
    });
    const photo = meal.photoId ? await photos.load(meal.photoId) : null;
    if (meal.photoId && photo === null) throw new Error('Das Foto des Gerichts konnte nicht geladen werden. Versuche es nochmals.');
    const previous = meal.published ? find(household.id, meal.published.recipeId) ?? null : null;
    const listed = await publishRecipe(store, household.id, key, meal, photo, previous, new Date());
    // Shown at once, so the meal does not count as changed until the list is loaded again.
    const entry: PublicEntry = { ...listed, author: authorOf(household.id), own: true };
    setState((s) => (s.kind === 'ready'
      ? { ...s, entries: [...s.entries.filter((e) => !(e.own && e.recipe.recipeId === listed.recipe.recipeId)), entry] }
      : s));
    reload();
    return { recipeId: listed.recipe.recipeId, photoId: meal.photoId };
  }, [store, household, photos, find, reload, authorOf]);

  const withdraw = useCallback(async (meal: Meal) => {
    const entry = meal.published ? find(household.id, meal.published.recipeId) : undefined;
    if (entry) await withdrawRecipe(store, entry);
    setState((s) => (s.kind === 'ready' ? { ...s, entries: s.entries.filter((e) => e !== entry) } : s));
    reload();
  }, [store, household.id, find, reload]);

  return useMemo(() => ({ householdId: household.id, state, authorOf, find, reload, publish, withdraw, autoStatus: () => undefined }),
    [household.id, state, authorOf, find, reload, publish, withdraw]);
};

/** How long after the last change a published meal is published again: typing in the recipe does not publish every letter. */
const AUTO_PUBLISH_DELAY = 2000;

/** What was published of a meal; a failed attempt is only repeated once this changes. */
const contentKey = (meal: Meal) => JSON.stringify([meal.name.trim(), meal.effort, meal.tags, meal.recipe, meal.photoId]);

/**
 * Publishes changes of published meals by themselves, one meal at a time,
 * shortly after the last change and only while the plan is valid.
 * Returns the API with `autoStatus` filled in.
 */
export const useAutoPublish = (
  api: PublicRecipesApi,
  plan: MealPlan,
  valid: boolean,
  edit: (change: (plan: MealPlan) => MealPlan) => void,
): PublicRecipesApi => {
  const [busy, setBusy] = useState<string | null>(null);
  const [failures, setFailures] = useState<Record<string, { key: string; message: string }>>({});
  const latest = useRef({ api, edit });
  latest.current = { api, edit };

  const changed = api.state.kind !== 'ready' ? [] : plan.meals.filter((meal) => {
    if (meal.source || !meal.published || meal.name.trim() === '') return false;
    const entry = api.find(api.householdId, meal.published.recipeId);
    return entry !== undefined && changedSincePublished(meal, entry.recipe);
  });
  const next = valid && busy === null ? changed.find((m) => failures[m.id]?.key !== contentKey(m)) : undefined;
  const nextKey = next ? `${next.id}:${contentKey(next)}` : null;

  useEffect(() => {
    if (!next) return;
    const meal = next;
    const timer = setTimeout(() => {
      setBusy(meal.id);
      latest.current.api.publish(meal).then(
        (published) => latest.current.edit((p) => updateMeal(p, meal.id, { published })),
        (error: unknown) => setFailures((f) => ({
          ...f,
          [meal.id]: { key: contentKey(meal), message: error instanceof Error && error.name === 'Error' ? error.message : describeError(error) },
        })),
      ).finally(() => setBusy(null));
    }, AUTO_PUBLISH_DELAY);
    return () => clearTimeout(timer);
    // Runs again only when what is to be published changes.
  }, [nextKey]);

  const autoStatus = useCallback((mealId: string): AutoPublishStatus | undefined => {
    if (busy === mealId) return { kind: 'publishing' };
    const meal = changed.find((m) => m.id === mealId);
    if (!meal) return undefined;
    const failure = failures[mealId];
    return failure && failure.key === contentKey(meal) ? { kind: 'failed', message: failure.message } : { kind: 'waiting' };
  }, [busy, changed, failures]);

  return useMemo(() => ({ ...api, autoStatus }), [api, autoStatus]);
};

export type { PublicRecipe };
