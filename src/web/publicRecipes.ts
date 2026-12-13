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
  /** For a published meal that was changed: whether the changes are out yet. */
  changeStatus(mealId: string): ChangeStatus | undefined;
  /** Publishes the changes of a published meal, if it has any; called when its editor is closed. */
  publishChanges(mealId: string): void;
}

export type ChangeStatus =
  | { kind: 'pending' }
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

  return useMemo(() => ({ householdId: household.id, state, authorOf, find, reload, publish, withdraw, changeStatus: () => undefined, publishChanges: () => undefined }),
    [household.id, state, authorOf, find, reload, publish, withdraw]);
};

/** What was published of a meal; a failed attempt is shown until this changes. */
const contentKey = (meal: Meal) => JSON.stringify([meal.name.trim(), meal.effort, meal.tags, meal.recipe, meal.photoId]);

const messageOf = (error: unknown) => (error instanceof Error && error.name === 'Error' ? error.message : describeError(error));

/**
 * Publishing the changes of a published meal when its editor is closed with
 * «Fertig». Returns the API with `changeStatus` and `publishChanges` filled in.
 */
export const usePublishChanges = (
  api: PublicRecipesApi,
  plan: MealPlan,
  valid: boolean,
  edit: (change: (plan: MealPlan) => MealPlan) => void,
): PublicRecipesApi => {
  const [requested, setRequested] = useState<string | null>(null);
  const [busy, setBusy] = useState<string | null>(null);
  const [failures, setFailures] = useState<Record<string, { key: string; message: string }>>({});

  const changed = useCallback((meal: Meal) => {
    if (meal.source || !meal.published) return false;
    const entry = api.find(api.householdId, meal.published.recipeId);
    return entry !== undefined && changedSincePublished(meal, entry.recipe);
  }, [api]);

  // Runs after the render that follows «Fertig», so the plan holds the last change.
  useEffect(() => {
    if (requested === null) return;
    setRequested(null);
    const meal = plan.meals.find((m) => m.id === requested);
    if (!meal || !changed(meal) || busy !== null) return;
    const fail = (message: string) => setFailures((f) => ({ ...f, [meal.id]: { key: contentKey(meal), message } }));
    if (!valid || meal.name.trim() === '') {
      fail('Veröffentlicht wird erst, wenn alle Eingaben gültig sind.');
      return;
    }
    setBusy(meal.id);
    api.publish(meal).then(
      (published) => edit((p) => updateMeal(p, meal.id, { published })),
      (error: unknown) => fail(messageOf(error)),
    ).finally(() => setBusy(null));
  }, [requested, plan, valid, changed, busy, api, edit]);

  const changeStatus = useCallback((mealId: string): ChangeStatus | undefined => {
    if (busy === mealId) return { kind: 'publishing' };
    const meal = plan.meals.find((m) => m.id === mealId);
    if (!meal || !changed(meal)) return undefined;
    const failure = failures[mealId];
    return failure && failure.key === contentKey(meal) ? { kind: 'failed', message: failure.message } : { kind: 'pending' };
  }, [busy, plan, changed, failures]);

  const publishChanges = useCallback((mealId: string) => setRequested(mealId), []);

  return useMemo(() => ({ ...api, changeStatus, publishChanges }), [api, changeStatus, publishChanges]);
};
