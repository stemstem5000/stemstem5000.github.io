import { z } from 'zod';
import { base64ToBytes, bytesToBase64, randomHex, utf8 } from './encoding';
import type { DataStore } from './github';
import { HOUSEHOLD_ID } from './householdFile';

/**
 * The list of households, signed by the admin (ECDSA P-256). The public key
 * is part of the app's code, the private key stays with the admin. Anyone
 * with access to the data repository can change the file, but without the
 * private key the signature breaks and the app refuses it: only the admin
 * can add households.
 */

export const REGISTRY_PATH = 'registry.json';
export const REGISTRY_FORMAT = 'meal-plan-registry';

export interface RegistryEntry {
  id: string;
  /** A label for the admin, visible to everyone with repository access; the plan's contents stay encrypted. */
  label: string;
  createdAt: string;
}

export interface Registry {
  format: typeof REGISTRY_FORMAT;
  formatVersion: 1;
  households: RegistryEntry[];
  /** base64 ECDSA P-256 / SHA-256 signature over the canonical form of the fields above. */
  signature: string;
}

export class InvalidRegistryError extends Error {
  constructor(message: string) {
    super(message);
    this.name = 'InvalidRegistryError';
  }
}

const ALGORITHM = { name: 'ECDSA', namedCurve: 'P-256' } as const;
const SIGN = { name: 'ECDSA', hash: 'SHA-256' } as const;

const registrySchema = z.object({
  format: z.literal(REGISTRY_FORMAT),
  formatVersion: z.literal(1),
  households: z.array(z.object({
    id: z.string().regex(HOUSEHOLD_ID),
    label: z.string().trim().min(1).max(100),
    createdAt: z.iso.datetime(),
  })),
  signature: z.string().min(1),
});

/** Exactly the bytes that are signed: fixed key order, so signing and checking always agree. */
const canonical = (households: RegistryEntry[]): Uint8Array<ArrayBuffer> => utf8(JSON.stringify({
  format: REGISTRY_FORMAT,
  formatVersion: 1,
  households: households.map(({ id, label, createdAt }) => ({ id, label, createdAt })),
}));

export const newHouseholdId = (): string => randomHex(8);

export interface AdminKeys {
  privateJwk: JsonWebKey;
  publicJwk: JsonWebKey;
}

export const generateAdminKeys = async (): Promise<AdminKeys> => {
  const pair = await crypto.subtle.generateKey(ALGORITHM, true, ['sign', 'verify']);
  const privateJwk = await crypto.subtle.exportKey('jwk', pair.privateKey);
  const publicJwk = await crypto.subtle.exportKey('jwk', pair.publicKey);
  return { privateJwk, publicJwk: { kty: publicJwk.kty, crv: publicJwk.crv, x: publicJwk.x, y: publicJwk.y } };
};

export const importPrivateKey = async (jwkText: string): Promise<CryptoKey> => {
  try {
    const jwk = JSON.parse(jwkText) as JsonWebKey;
    return await crypto.subtle.importKey('jwk', { ...jwk, key_ops: ['sign'] }, ALGORITHM, false, ['sign']);
  } catch {
    throw new InvalidRegistryError('Der Admin-Schlüssel ist ungültig.');
  }
};

const importPublicKey = (jwk: JsonWebKey): Promise<CryptoKey> =>
  crypto.subtle.importKey('jwk', { kty: jwk.kty, crv: jwk.crv, x: jwk.x, y: jwk.y }, ALGORITHM, false, ['verify']);

export const signRegistry = async (privateKey: CryptoKey, households: RegistryEntry[]): Promise<Registry> => {
  const signature = await crypto.subtle.sign(SIGN, privateKey, canonical(households));
  return { format: REGISTRY_FORMAT, formatVersion: 1, households, signature: bytesToBase64(new Uint8Array(signature)) };
};

export const serializeRegistry = (registry: Registry): string => `${JSON.stringify(registry, null, 2)}\n`;

/** Parses the file and checks the signature; throws InvalidRegistryError if anything is off. */
export const verifyRegistry = async (publicJwk: JsonWebKey, text: string): Promise<Registry> => {
  let raw: unknown;
  try {
    raw = JSON.parse(text);
  } catch {
    throw new InvalidRegistryError('Das Haushaltsverzeichnis ist kein gültiges JSON.');
  }
  const result = registrySchema.safeParse(raw);
  if (!result.success) throw new InvalidRegistryError('Das Haushaltsverzeichnis hat ein ungültiges Format.');
  const registry = result.data as Registry;
  let valid = false;
  try {
    valid = await crypto.subtle.verify(SIGN, await importPublicKey(publicJwk), base64ToBytes(registry.signature), canonical(registry.households));
  } catch {
    valid = false;
  }
  if (!valid) throw new InvalidRegistryError('Die Signatur des Haushaltsverzeichnisses stimmt nicht – es wurde ohne Admin-Schlüssel verändert.');
  return registry;
};

/** True if the private key belongs to the public key built into the app. */
export const keysMatch = async (privateKey: CryptoKey, publicJwk: JsonWebKey): Promise<boolean> => {
  const probe = await signRegistry(privateKey, []);
  try {
    await verifyRegistry(publicJwk, serializeRegistry(probe));
    return true;
  } catch {
    return false;
  }
};

export interface LoadedRegistry {
  households: RegistryEntry[];
  /** sha of the newest registry.json, needed to write the next version; null if there is none yet. */
  sha: string | null;
  /** True if the newest version was not signed by the admin and an older, valid one is used instead. */
  tampered: boolean;
  /** The validly signed file that was used, for the device to keep as a fallback. */
  text: string;
}

/** How many old versions are checked for a valid signature before giving up. */
const MAX_REGISTRY_VERSIONS = 500;

/**
 * Loads the newest correctly signed registry. If someone with repository
 * access replaced it, the newest valid version from the history is used, so
 * a forged registry neither adds households nor locks everyone out. If even
 * that is buried under too many forged versions, `cached` (the last valid
 * registry this device saw) is used.
 */
export const loadRegistry = async (store: DataStore, publicJwk: JsonWebKey, cached: string | null = null): Promise<LoadedRegistry | null> => {
  const latest = await store.read(REGISTRY_PATH);
  if (latest === null) return null;
  const valid = async (text: string) => {
    try {
      return (await verifyRegistry(publicJwk, text)).households;
    } catch (error) {
      if (!(error instanceof InvalidRegistryError)) throw error;
      return null;
    }
  };

  const current = await valid(latest.text);
  if (current) return { households: current, sha: latest.sha, tampered: false, text: latest.text };

  let checked = 0;
  for (let page = 1; checked < MAX_REGISTRY_VERSIONS; page++) {
    const commits = await store.history(REGISTRY_PATH, page);
    if (commits.length === 0) break;
    for (const commit of commits) {
      if (++checked > MAX_REGISTRY_VERSIONS) break;
      const text = await store.readAt(REGISTRY_PATH, commit.sha);
      const households = text === null ? null : await valid(text);
      if (households) return { households, sha: latest.sha, tampered: true, text: text! };
    }
  }

  const fallback = cached === null ? null : await valid(cached);
  if (fallback) return { households: fallback, sha: latest.sha, tampered: true, text: cached! };
  throw new InvalidRegistryError('Das Haushaltsverzeichnis wurde ohne Admin-Schlüssel verändert, und es gibt keine gültige frühere Version.');
};
