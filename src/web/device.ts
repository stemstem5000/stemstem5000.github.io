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
