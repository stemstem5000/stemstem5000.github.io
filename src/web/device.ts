import { fromBase64Url, toBase64Url } from '../storage/encoding';
import { HOUSEHOLD_ID } from '../storage/householdFile';

/**
 * What a device remembers: which household it belongs to, the token for the
 * data repository (local storage) and the household key (IndexedDB, stored
 * as a non-extractable CryptoKey: usable, but not readable).
 */

export interface DeviceAccess {
  householdId: string;
  token: string;
}

const ACCESS_KEY = 'meal-plan-app:access';

export const loadAccess = (): DeviceAccess | undefined => {
  try {
    const raw = JSON.parse(localStorage.getItem(ACCESS_KEY) ?? 'null') as Partial<DeviceAccess> | null;
    if (raw && typeof raw.householdId === 'string' && HOUSEHOLD_ID.test(raw.householdId) && typeof raw.token === 'string') {
      return { householdId: raw.householdId, token: raw.token };
    }
  } catch {
    // ignore broken entries
  }
  return undefined;
};

export const storeAccess = (access: DeviceAccess): void => localStorage.setItem(ACCESS_KEY, JSON.stringify(access));
export const clearAccess = (): void => localStorage.removeItem(ACCESS_KEY);

// What this device has seen, to notice files that were reset or forged later.

const REVISION_PREFIX = 'meal-plan-app:revision:';
const REGISTRY_KEY = 'meal-plan-app:registry';

/**
 * The highest revision of the household's plan this device has seen. Bound
 * to the key's salt: a household set up anew starts counting again.
 */
export const loadSeenRevision = (householdId: string, salt: string): number => {
  try {
    const raw = JSON.parse(localStorage.getItem(REVISION_PREFIX + householdId) ?? 'null') as { salt?: unknown; revision?: unknown } | null;
    if (raw && raw.salt === salt && typeof raw.revision === 'number' && Number.isSafeInteger(raw.revision)) return raw.revision;
  } catch {
    // ignore broken entries
  }
  return 0;
};

export const storeSeenRevision = (householdId: string, salt: string, revision: number): void => {
  if (revision <= loadSeenRevision(householdId, salt)) return;
  try {
    localStorage.setItem(REVISION_PREFIX + householdId, JSON.stringify({ salt, revision }));
  } catch {
    // storage full or disabled: the check is weaker, the app still works
  }
};

/** The last validly signed household registry, as a fallback if the one in the repository is forged. */
export const loadCachedRegistry = (): string | null => localStorage.getItem(REGISTRY_KEY);

export const storeCachedRegistry = (text: string): void => {
  try {
    localStorage.setItem(REGISTRY_KEY, text);
  } catch {
    // only a fallback
  }
};

// Signing keys of the households, as this device first saw them: a key file replaced later does not change them.

const SIGNING_KEYS = 'meal-plan-app:signing-keys';

export const loadKeyPins = (): Record<string, string> => {
  try {
    const raw = JSON.parse(localStorage.getItem(SIGNING_KEYS) ?? '{}') as unknown;
    return raw && typeof raw === 'object' ? raw as Record<string, string> : {};
  } catch {
    return {};
  }
};

export const storeKeyPin = (householdId: string, jwkText: string): void => {
  const pins = loadKeyPins();
  if (pins[householdId]) return;
  try {
    localStorage.setItem(SIGNING_KEYS, JSON.stringify({ ...pins, [householdId]: jwkText }));
  } catch {
    // only a second line of defence
  }
};

// Invitations: a link whose fragment (never sent to any server) carries household and token.

const JOIN_PREFIX = '#join=';

export const inviteLink = (access: DeviceAccess, base = `${location.origin}${location.pathname}`): string =>
  `${base}${JOIN_PREFIX}${toBase64Url(JSON.stringify({ h: access.householdId, t: access.token }))}`;

/** Reads a full invite link or just its fragment; undefined if it is not one. */
export const parseInvite = (text: string): DeviceAccess | undefined => {
  const index = text.indexOf(JOIN_PREFIX);
  if (index < 0) return undefined;
  try {
    const raw = JSON.parse(fromBase64Url(text.slice(index + JOIN_PREFIX.length).trim())) as { h?: unknown; t?: unknown };
    if (typeof raw.h === 'string' && HOUSEHOLD_ID.test(raw.h) && typeof raw.t === 'string' && raw.t.length > 0) {
      return { householdId: raw.h, token: raw.t };
    }
  } catch {
    // not an invite
  }
  return undefined;
};

// Household keys in IndexedDB

interface StoredKey {
  householdId: string;
  /** Salt the key was derived with; a new passphrase means a new salt. */
  salt: string;
  key: CryptoKey;
}

const DB_NAME = 'meal-plan-app';
const STORE = 'keys';

const openDb = (): Promise<IDBDatabase> => new Promise((resolve, reject) => {
  const request = indexedDB.open(DB_NAME, 1);
  request.onupgradeneeded = () => request.result.createObjectStore(STORE, { keyPath: 'householdId' });
  request.onsuccess = () => resolve(request.result);
  request.onerror = () => reject(request.error);
});

const run = async <T>(mode: IDBTransactionMode, action: (store: IDBObjectStore) => IDBRequest): Promise<T> => {
  const db = await openDb();
  try {
    return await new Promise<T>((resolve, reject) => {
      const request = action(db.transaction(STORE, mode).objectStore(STORE));
      request.onsuccess = () => resolve(request.result as T);
      request.onerror = () => reject(request.error);
    });
  } finally {
    db.close();
  }
};

export const storeKey = (entry: StoredKey): Promise<unknown> => run('readwrite', (s) => s.put(entry));

export const loadKey = async (householdId: string): Promise<StoredKey | undefined> => {
  try {
    return await run<StoredKey | undefined>('readonly', (s) => s.get(householdId));
  } catch {
    return undefined;
  }
};

export const clearKey = (householdId: string): Promise<unknown> => run('readwrite', (s) => s.delete(householdId)).catch(() => undefined);
