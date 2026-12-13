import { z } from 'zod';
import { MAX_INGREDIENTS_LENGTH, MAX_RECIPE_LENGTH, PHOTO_ID, PUBLIC_ID, splitRecipe, type Effort, type Meal, type SharedRecipe } from '../domain';
import { decryptText, encryptText } from './crypto';
import { base64ToBytes, bytesToBase64, randomHex, utf8 } from './encoding';
import { ConflictError, type DataStore } from './github';
import type { Household } from './householdSync';
import { isPhotoDataUrl, InvalidPhotoError } from './photos';

/**
 * Recipes a household publishes for all other households.
 *
 * Every token can write every file in the data repository, so the files
 * themselves cannot stop another household from changing a recipe. Instead
 * each household signs its recipes (ECDSA P-256). Its private key is stored
 * encrypted with the household's key; the public key lies openly next to the
 * recipes. The first public key ever stored for a household counts (the
 * repository's history shows which one that was), and each device remembers
 * the keys it has seen. A recipe changed by anyone else fails the check and
 * is not shown.
 *
 * Published recipes and their photos are not encrypted: every household in
 * the repository is meant to read them.
 */

const ALGORITHM = { name: 'ECDSA', namedCurve: 'P-256' } as const;
const SIGN = { name: 'ECDSA', hash: 'SHA-256' } as const;

const KEY_FORMAT = 'meal-plan-signing-key';
const SECRET_FORMAT = 'meal-plan-signing-secret';
const RECIPE_FORMAT = 'meal-plan-public-recipe';
const PHOTO_FORMAT = 'meal-plan-public-photo';

export const RECIPES_DIR = 'public/recipes';
export const publicKeyPath = (householdId: string): string => `public/keys/${householdId}.json`;
export const signingSecretPath = (householdId: string): string => `households/${householdId}.signing.json`;
export const recipePath = (householdId: string, recipeId: string): string => `${RECIPES_DIR}/${householdId}/${recipeId}.json`;
export const publicPhotoPath = (photoId: string): string => `public/photos/${photoId}.json`;

/** Another key than this household's own is the one that counts for it. */
export class KeyTakenError extends Error {
  constructor() {
    super('Für euren Haushalt ist schon ein anderer Signaturschlüssel eingetragen. Deshalb könnt ihr nichts veröffentlichen. '
      + 'Wende dich an den Admin.');
    this.name = 'KeyTakenError';
  }
}

export class InvalidRecipeError extends Error {
  constructor(message = 'Das veröffentlichte Rezept ist beschädigt oder nicht vom angegebenen Haushalt signiert.') {
    super(message);
    this.name = 'InvalidRecipeError';
  }
}

// Keys

const coordinate = z.string().regex(/^[A-Za-z0-9_-]{43}$/);
const publicJwkSchema = z.object({ kty: z.literal('EC'), crv: z.literal('P-256'), x: coordinate, y: coordinate });
export type PublicJwk = z.infer<typeof publicJwkSchema>;

const keyFileSchema = z.object({
  format: z.literal(KEY_FORMAT),
  formatVersion: z.literal(1),
  householdId: z.string().regex(PUBLIC_ID),
  publicKey: publicJwkSchema,
});

const toPublicJwk = (jwk: JsonWebKey): PublicJwk => publicJwkSchema.parse({ kty: jwk.kty, crv: jwk.crv, x: jwk.x, y: jwk.y });

/** A stable text form of a public key, to compare and remember keys. */
export const keyId = (jwk: PublicJwk): string => `${jwk.x}.${jwk.y}`;

export const importVerifyKey = (jwk: PublicJwk): Promise<CryptoKey> =>
  crypto.subtle.importKey('jwk', { ...jwk }, ALGORITHM, false, ['verify']);

/** The public key in one version of a household's key file; null if that version is not a valid key file for it. */
export const parseKeyFile = (text: string, householdId: string): PublicJwk | null => {
  try {
    const parsed = keyFileSchema.safeParse(JSON.parse(text));
    return parsed.success && parsed.data.householdId === householdId ? parsed.data.publicKey : null;
  } catch {
    return null;
  }
};

const serializeKeyFile = (householdId: string, publicKey: PublicJwk): string =>
  `${JSON.stringify({ format: KEY_FORMAT, formatVersion: 1, householdId, publicKey }, null, 2)}\n`;

/** How many versions of a key file are looked at; a household writes it once. */
const MAX_KEY_VERSIONS = 300;

/**
 * The household's public key: the first valid one ever stored for it. Later
 * versions of the file, written by anyone, do not count. Null if there is none.
 */
export const firstPublicKey = async (store: DataStore, householdId: string): Promise<PublicJwk | null> => {
  const path = publicKeyPath(householdId);
  const commits: string[] = [];
  for (let page = 1; commits.length < MAX_KEY_VERSIONS; page++) {
    const list = await store.history(path, page);
    if (list.length === 0) break;
    commits.push(...list.map((c) => c.sha));
  }
  for (const sha of commits.slice(0, MAX_KEY_VERSIONS).reverse()) {
    const text = await store.readAt(path, sha);
    const key = text === null ? null : parseKeyFile(text, householdId);
    if (key) return key;
  }
  return null;
};

const secretContext = (householdId: string) => `${SECRET_FORMAT}:v1:${householdId}`;

const secretFileSchema = z.object({
  format: z.literal(SECRET_FORMAT),
  formatVersion: z.literal(1),
  householdId: z.string().regex(PUBLIC_ID),
  cipher: z.object({ name: z.literal('AES-GCM'), iv: z.string() }),
  data: z.string(),
});

/** The household's private signing key; `jwk` is null if there is none, or only a file that is not the household's. */
const readSecret = async (store: DataStore, household: Household): Promise<{ jwk: JsonWebKey | null; sha: string | null }> => {
  const remote = await store.read(signingSecretPath(household.id));
  if (remote === null) return { jwk: null, sha: null };
  try {
    const file = secretFileSchema.parse(JSON.parse(remote.text));
    if (file.householdId !== household.id) return { jwk: null, sha: remote.sha };
    const text = await decryptText(household.key, { iv: file.cipher.iv, data: file.data }, secretContext(household.id));
    return { jwk: JSON.parse(text) as JsonWebKey, sha: remote.sha };
  } catch (error) {
    if (error instanceof Error && error.name === 'RemoteError') throw error;
    return { jwk: null, sha: remote.sha }; // made by someone else: replaced below
  }
};

const createSecret = async (store: DataStore, household: Household, sha: string | null): Promise<JsonWebKey> => {
  const pair = await crypto.subtle.generateKey(ALGORITHM, true, ['sign', 'verify']);
  const privateJwk = await crypto.subtle.exportKey('jwk', pair.privateKey);
  const encrypted = await encryptText(household.key, JSON.stringify(privateJwk), secretContext(household.id));
  const text = `${JSON.stringify({
    format: SECRET_FORMAT, formatVersion: 1, householdId: household.id, cipher: { name: 'AES-GCM', iv: encrypted.iv }, data: encrypted.data,
  }, null, 2)}\n`;
  await store.write(signingSecretPath(household.id), text, sha, `Signaturschlüssel für Haushalt ${household.id}`);
  return privateJwk;
};

/**
 * The household's signing key, created on first use: the private part
 * encrypted for the household, the public part openly as its key file.
 * Throws KeyTakenError if another public key was stored for the household first.
 */
export const ensureSigningKey = async (store: DataStore, household: Household): Promise<CryptoKey> => {
  let { jwk: secret, sha } = await readSecret(store, household);
  if (secret === null) {
    try {
      secret = await createSecret(store, household, sha);
    } catch (error) {
      if (!(error instanceof ConflictError)) throw error;
      secret = (await readSecret(store, household)).jwk; // another device of the household was quicker
      if (secret === null) throw error;
    }
  }
  const own = toPublicJwk(secret);

  let first = await firstPublicKey(store, household.id);
  if (first === null) {
    const current = await store.read(publicKeyPath(household.id));
    try {
      await store.write(publicKeyPath(household.id), serializeKeyFile(household.id, own), current?.sha ?? null,
        `Öffentlicher Schlüssel für Haushalt ${household.id}`);
    } catch (error) {
      if (!(error instanceof ConflictError)) throw error;
    }
    first = await firstPublicKey(store, household.id);
  }
  if (first === null || keyId(first) !== keyId(own)) throw new KeyTakenError();
  return crypto.subtle.importKey('jwk', { ...secret, key_ops: ['sign'] }, ALGORITHM, false, ['sign']);
};

// Recipes

const effortSchema = z.enum(['quick', 'normal', 'elaborate']);

const recipeFileSchema = z.object({
  format: z.literal(RECIPE_FORMAT),
  // 1: one recipe text; 2: ingredients and preparation apart.
  formatVersion: z.union([z.literal(1), z.literal(2)]),
  householdId: z.string().regex(PUBLIC_ID),
  recipeId: z.string().regex(PUBLIC_ID),
  version: z.number().int().min(1).max(Number.MAX_SAFE_INTEGER),
  publishedAt: z.iso.datetime(),
  name: z.string().trim().min(1).max(100),
  effort: effortSchema,
  tags: z.array(z.string().trim().min(1).max(30)).max(20),
  ingredients: z.string().max(MAX_INGREDIENTS_LENGTH).optional(),
  recipe: z.string().max(MAX_RECIPE_LENGTH),
  photoId: z.string().regex(PHOTO_ID).nullable(),
  signature: z.string().min(1),
});

export interface PublicRecipe extends SharedRecipe {
  publishedAt: string;
}

const RECIPE_FORMAT_VERSION = 2;

/** Exactly the bytes that are signed. Household and recipe id are part of it, so a recipe cannot be passed off as another one. */
const canonical = (r: Omit<PublicRecipe, 'ingredients'> & { ingredients?: string | undefined }, formatVersion: 1 | 2): Uint8Array<ArrayBuffer> => utf8(JSON.stringify(
  formatVersion === 1
    ? [RECIPE_FORMAT, 1, r.householdId, r.recipeId, r.version, r.publishedAt, r.name, r.effort, r.tags, r.recipe, r.photoId]
    : [RECIPE_FORMAT, 2, r.householdId, r.recipeId, r.version, r.publishedAt, r.name, r.effort, r.tags, r.ingredients ?? '', r.recipe, r.photoId],
));

export const signRecipe = async (signKey: CryptoKey, recipe: PublicRecipe): Promise<string> => {
  const signature = await crypto.subtle.sign(SIGN, signKey, canonical(recipe, RECIPE_FORMAT_VERSION));
  const { householdId, recipeId, version, publishedAt, name, effort, tags, ingredients, recipe: text, photoId } = recipe;
  return `${JSON.stringify({
    format: RECIPE_FORMAT, formatVersion: RECIPE_FORMAT_VERSION, householdId, recipeId, version, publishedAt, name, effort, tags,
    ingredients, recipe: text, photoId, signature: bytesToBase64(new Uint8Array(signature)),
  }, null, 2)}\n`;
};

/** Checks format, place and signature; throws InvalidRecipeError if anything is off. */
export const verifyRecipe = async (text: string, householdId: string, recipeId: string, verifyKey: CryptoKey): Promise<PublicRecipe> => {
  let raw: unknown;
  try {
    raw = JSON.parse(text);
  } catch {
    throw new InvalidRecipeError();
  }
  const parsed = recipeFileSchema.safeParse(raw);
  if (!parsed.success) throw new InvalidRecipeError();
  const { signature, format: _format, formatVersion, ...signed } = parsed.data;
  if (signed.householdId !== householdId || signed.recipeId !== recipeId) throw new InvalidRecipeError();
  if (formatVersion === 2 && signed.ingredients === undefined) throw new InvalidRecipeError();
  let valid = false;
  try {
    valid = await crypto.subtle.verify(SIGN, verifyKey, base64ToBytes(signature), canonical(signed, formatVersion));
  } catch {
    valid = false;
  }
  if (!valid) throw new InvalidRecipeError();
  // Recipes published before ingredients had their own field are split for showing, like old meals.
  return formatVersion === 1 ? { ...signed, ...splitRecipe(signed.recipe) } : { ...signed, ingredients: signed.ingredients ?? '' };
};

export interface ListedRecipe {
  recipe: PublicRecipe;
  /** Needed to publish the next version or to withdraw it. */
  sha: string;
}

export interface RecipeListing {
  recipes: ListedRecipe[];
  /** Files that are not genuine recipes of a known household: changed by someone else, or broken. */
  rejected: number;
}

const FILE_NAME = /^([a-f0-9]{16})\.json$/;

/** All published recipes of the households whose keys are given. */
export const listRecipes = async (store: DataStore, keys: Map<string, CryptoKey>): Promise<RecipeListing> => {
  const dirs = (await store.list(RECIPES_DIR)).filter((e) => e.type === 'dir' && keys.has(e.name));
  let rejected = 0;
  const perHousehold = await Promise.all(dirs.map(async ({ name: householdId }) => {
    const files = await store.list(`${RECIPES_DIR}/${householdId}`);
    const found = await Promise.all(files.map(async (file): Promise<ListedRecipe | null> => {
      const recipeId = file.type === 'file' ? FILE_NAME.exec(file.name)?.[1] : undefined;
      if (!recipeId) return null;
      const remote = await store.read(recipePath(householdId, recipeId));
      if (remote === null) return null;
      try {
        return { recipe: await verifyRecipe(remote.text, householdId, recipeId, keys.get(householdId)!), sha: remote.sha };
      } catch (error) {
        if (!(error instanceof InvalidRecipeError)) throw error;
        rejected++;
        return null;
      }
    }));
    return found.filter((r) => r !== null);
  }));
  return { recipes: perHousehold.flat(), rejected };
};

/**
 * Publishes the meal as a recipe of the household, or a new version of it.
 * `photo` is the meal's photo as data URL. Returns what was published.
 */
export const publishRecipe = async (
  store: DataStore,
  householdId: string,
  signKey: CryptoKey,
  meal: Meal,
  photo: string | null,
  previous: ListedRecipe | null,
  now: Date,
): Promise<ListedRecipe> => {
  const photoId = photo === null ? null : await writePublicPhoto(store, photo);
  const recipe: PublicRecipe = {
    householdId,
    recipeId: previous?.recipe.recipeId ?? meal.published?.recipeId ?? randomHex(8),
    // Based on the time, so it keeps growing even if the file was deleted in between.
    version: Math.max(now.getTime(), (previous?.recipe.version ?? 0) + 1),
    publishedAt: now.toISOString(),
    name: meal.name.trim(),
    effort: meal.effort as Effort,
    tags: [...meal.tags],
    ingredients: meal.ingredients,
    recipe: meal.recipe,
    photoId,
  };
  const path = recipePath(householdId, recipe.recipeId);
  const sha = previous?.sha ?? (await store.read(path))?.sha ?? null;
  const newSha = await store.write(path, await signRecipe(signKey, recipe), sha, `Rezept «${recipe.name}» veröffentlicht`);
  return { recipe, sha: newSha };
};

export const withdrawRecipe = (store: DataStore, listed: ListedRecipe): Promise<void> =>
  store.remove(recipePath(listed.recipe.householdId, listed.recipe.recipeId), listed.sha, `Rezept «${listed.recipe.name}» zurückgezogen`);

// Photos of published recipes: the id is derived from the content, so a changed file is noticed.

const photoFileSchema = z.object({ format: z.literal(PHOTO_FORMAT), formatVersion: z.literal(1), photoId: z.string().regex(PHOTO_ID), dataUrl: z.string() });

export const contentPhotoId = async (dataUrl: string): Promise<string> => {
  const hash = new Uint8Array(await crypto.subtle.digest('SHA-256', utf8(dataUrl)));
  return [...hash.subarray(0, 8)].map((b) => b.toString(16).padStart(2, '0')).join('');
};

export const writePublicPhoto = async (store: DataStore, dataUrl: string): Promise<string> => {
  if (!isPhotoDataUrl(dataUrl)) throw new InvalidPhotoError();
  const photoId = await contentPhotoId(dataUrl);
  const path = publicPhotoPath(photoId);
  const current = await store.read(path);
  if (current !== null && (await parsePublicPhoto(current.text, photoId)) !== null) return photoId;
  const text = `${JSON.stringify({ format: PHOTO_FORMAT, formatVersion: 1, photoId, dataUrl })}\n`;
  try {
    await store.write(path, text, current?.sha ?? null, `Foto ${photoId} veröffentlicht`);
  } catch (error) {
    if (!(error instanceof ConflictError)) throw error; // someone published the same photo at the same time
  }
  return photoId;
};

const parsePublicPhoto = async (text: string, photoId: string): Promise<string | null> => {
  try {
    const file = photoFileSchema.parse(JSON.parse(text));
    if (file.photoId !== photoId || !isPhotoDataUrl(file.dataUrl)) return null;
    return (await contentPhotoId(file.dataUrl)) === photoId ? file.dataUrl : null;
  } catch {
    return null;
  }
};

/** The public photo; null if there is none. Throws InvalidPhotoError if the file does not match its id. */
export const readPublicPhoto = async (store: DataStore, photoId: string): Promise<string | null> => {
  if (!PHOTO_ID.test(photoId)) return null;
  const remote = await store.read(publicPhotoPath(photoId));
  if (remote === null) return null;
  const dataUrl = await parsePublicPhoto(remote.text, photoId);
  if (dataUrl === null) throw new InvalidPhotoError();
  return dataUrl;
};
