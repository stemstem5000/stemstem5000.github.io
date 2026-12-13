import { describe, expect, it } from 'vitest';
import { applyRecipeUpdates, detachMeal, importRecipe, validateMealPlan, type Meal } from '../../src/domain';
import { deriveKey, newKdfParams } from '../../src/storage/crypto';
import { memoryStore } from '../../src/storage/github';
import {
  contentPhotoId,
  ensureSigningKey,
  firstPublicKey,
  importVerifyKey,
  KeyTakenError,
  listRecipes,
  publicKeyPath,
  publicPhotoPath,
  publishRecipe,
  readPublicPhoto,
  recipePath,
  withdrawRecipe,
} from '../../src/storage/publicRecipes';
import { InvalidPhotoError } from '../../src/storage/photos';
import { testPlan } from '../fixtures';

const A = 'aaaaaaaaaaaaaaaa';
const B = 'bbbbbbbbbbbbbbbb';
const PHOTO = 'data:image/jpeg;base64,/9j/4AAQSkZJRg==';
const NOW = new Date('2026-12-14T10:00:00Z');

const household = async (id: string, passphrase = `passphrase von ${id}`) => ({ id, key: await deriveKey(passphrase, newKdfParams(1000)) });
const meal: Meal = { ...testPlan.meals[1]!, recipe: 'Zwiebeln anbraten …', tags: ['vegetarisch'] };

const keysOf = async (store: ReturnType<typeof memoryStore>, ids: string[]) => {
  const keys = new Map<string, CryptoKey>();
  for (const id of ids) {
    const jwk = await firstPublicKey(store, id);
    if (jwk) keys.set(id, await importVerifyKey(jwk));
  }
  return keys;
};

describe('signing keys', () => {
  it('are created once and found again by every device of the household', async () => {
    const store = memoryStore();
    const a = await household(A);
    await ensureSigningKey(store, a);
    const first = await firstPublicKey(store, A);
    await ensureSigningKey(store, a);
    expect(await firstPublicKey(store, A)).toEqual(first);
    expect(store.files.get(publicKeyPath(A))).toHaveLength(1);
  });

  it('cannot be replaced by another household: the first one counts', async () => {
    const store = memoryStore();
    const a = await household(A);
    const b = await household(B);
    await ensureSigningKey(store, a);
    const genuine = await firstPublicKey(store, A);
    // B overwrites A's key file with its own key.
    await ensureSigningKey(store, b);
    const bKeyFile = (await store.read(publicKeyPath(B)))!.text;
    const current = await store.read(publicKeyPath(A));
    await store.write(publicKeyPath(A), bKeyFile.replace(B, A), current!.sha, 'gefälscht');
    expect(await firstPublicKey(store, A)).toEqual(genuine);
  });

  it('refuse to publish for a household whose key someone else stored first', async () => {
    const store = memoryStore();
    const a = await household(A);
    const impostor = await household(A, 'eine ganz andere passphrase');
    await ensureSigningKey(store, impostor);
    await expect(ensureSigningKey(store, a)).rejects.toBeInstanceOf(KeyTakenError);
  });
});

describe('published recipes', () => {
  it('are listed for all households and can be imported', async () => {
    const store = memoryStore();
    const a = await household(A);
    const signKey = await ensureSigningKey(store, a);
    await publishRecipe(store, A, signKey, meal, PHOTO, null, NOW);

    const { recipes, rejected } = await listRecipes(store, await keysOf(store, [A, B]));
    expect(rejected).toBe(0);
    expect(recipes).toHaveLength(1);
    const { recipe } = recipes[0]!;
    expect(recipe).toMatchObject({ householdId: A, name: meal.name, effort: meal.effort, tags: meal.tags, recipe: meal.recipe });
    expect(recipe.photoId).toBe(await contentPhotoId(PHOTO));
    expect(await readPublicPhoto(store, recipe.photoId!)).toBe(PHOTO);

    const imported = importRecipe(testPlan, recipe);
    const added = imported.plan.meals.find((m) => m.id === imported.mealId)!;
    expect(added.source).toEqual({ householdId: A, recipeId: recipe.recipeId, version: recipe.version });
    expect(validateMealPlan(imported.plan).ok).toBe(true);
    // Importing twice keeps one meal; a copy is a meal of its own without a source.
    expect(importRecipe(imported.plan, recipe).plan).toBe(imported.plan);
    const copied = importRecipe(imported.plan, recipe, true);
    expect(copied.plan.meals.find((m) => m.id === copied.mealId)!.source).toBeNull();
    expect(detachMeal(imported.plan, imported.mealId).meals.find((m) => m.id === imported.mealId)!.source).toBeNull();
  });

  it('bring imported meals up to date, but never back to an older version', async () => {
    const store = memoryStore();
    const a = await household(A);
    const signKey = await ensureSigningKey(store, a);
    const first = await publishRecipe(store, A, signKey, meal, null, null, NOW);
    const { plan, mealId } = importRecipe({ ...testPlan, meals: [] }, first.recipe);
    const planned = { ...plan, meals: plan.meals.map((m) => ({ ...m, frequency: 'rare' as const })) };

    const second = await publishRecipe(store, A, signKey, { ...meal, recipe: 'Neu: Kokosmilch dazu' }, null, first, new Date('2026-12-15T10:00:00Z'));
    expect(second.recipe.recipeId).toBe(first.recipe.recipeId);
    const updated = applyRecipeUpdates(planned, [second.recipe]);
    const after = updated.meals.find((m) => m.id === mealId)!;
    expect(after.recipe).toBe('Neu: Kokosmilch dazu');
    expect(after.frequency).toBe('rare'); // the household's own choice stays
    expect(applyRecipeUpdates(updated, [first.recipe])).toBe(updated);
  });

  it('changed by another household are rejected', async () => {
    const store = memoryStore();
    const a = await household(A);
    const b = await household(B);
    const aKey = await ensureSigningKey(store, a);
    const bKey = await ensureSigningKey(store, b);
    const listed = await publishRecipe(store, A, aKey, meal, null, null, NOW);
    const path = recipePath(A, listed.recipe.recipeId);

    // Edited by hand: the signature no longer fits.
    await store.write(path, (await store.read(path))!.text.replace('Zwiebeln', 'Gift'), listed.sha, 'verändert');
    expect(await listRecipes(store, await keysOf(store, [A, B]))).toEqual({ recipes: [], rejected: 1 });

    // Signed by B, but placed as A's recipe.
    const forged = await publishRecipe(store, B, bKey, { ...meal, published: { recipeId: listed.recipe.recipeId, photoId: null } }, null, null, NOW);
    const bText = (await store.read(recipePath(B, forged.recipe.recipeId)))!.text;
    await store.write(path, bText, (await store.read(path))!.sha, 'untergeschoben');
    const listing = await listRecipes(store, await keysOf(store, [A, B]));
    expect(listing.recipes.map((r) => r.recipe.householdId)).toEqual([B]);
    expect(listing.rejected).toBe(1);
  });

  it('of households without a known key are not listed', async () => {
    const store = memoryStore();
    const a = await household(A);
    await publishRecipe(store, A, await ensureSigningKey(store, a), meal, null, null, NOW);
    expect((await listRecipes(store, await keysOf(store, [B]))).recipes).toEqual([]);
  });

  it('can be withdrawn', async () => {
    const store = memoryStore();
    const a = await household(A);
    const listed = await publishRecipe(store, A, await ensureSigningKey(store, a), meal, null, null, NOW);
    await withdrawRecipe(store, listed);
    expect((await listRecipes(store, await keysOf(store, [A]))).recipes).toEqual([]);
  });
});

describe('public photos', () => {
  it('must match their id', async () => {
    const store = memoryStore();
    const a = await household(A);
    const listed = await publishRecipe(store, A, await ensureSigningKey(store, a), meal, PHOTO, null, NOW);
    const path = publicPhotoPath(listed.recipe.photoId!);
    const other = 'data:image/jpeg;base64,/9j/4AAQSkZJRgAA';
    await store.write(path, (await store.read(path))!.text.replace(PHOTO, other), (await store.read(path))!.sha, 'ersetzt');
    await expect(readPublicPhoto(store, listed.recipe.photoId!)).rejects.toBeInstanceOf(InvalidPhotoError);
    expect(await readPublicPhoto(store, '0000000000000000')).toBeNull();
  });
});
