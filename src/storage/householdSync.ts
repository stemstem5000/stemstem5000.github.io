import { mergePlans, type MealPlan } from '../domain';
import { DecryptionError, type KdfParams } from './crypto';
import type { DataStore } from './github';
import {
  decryptHousehold,
  encryptHousehold,
  householdPath,
  InvalidHouseholdFileError,
  parseHouseholdFile,
  serializeHouseholdFile,
  type HouseholdFile,
} from './householdFile';

/**
 * Loading and saving a household's plan. Saving never overwrites a change
 * made elsewhere: on a conflict the latest version is loaded, both changes
 * are merged and the result is saved on top.
 */

/** The state last read from or written to the repository. */
export interface Synced {
  plan: MealPlan;
  sha: string;
  savedAt: string;
  kdf: KdfParams;
  /** See HouseholdContent.revision. */
  revision: number;
}

export interface Household {
  id: string;
  key: CryptoKey;
}

/** The file in the repository is older than a version this device has already seen: someone wrote an old version back. */
export class RollbackError extends Error {
  constructor(readonly found: number, readonly expected: number) {
    super('Im Repository liegt eine ältere Version eures Plans als die, die dieses Gerät schon kannte – jemand hat sie zurückgesetzt. '
      + 'Lade die Seite neu, um die neuste gültige Version wiederherzustellen.');
    this.name = 'RollbackError';
  }
}

/** The household's file was deleted from the repository. */
export class MissingHouseholdError extends Error {
  constructor() {
    super('Die Datei eures Haushalts wurde aus dem Repository gelöscht. Lade die Seite neu, um sie aus dem Verlauf wiederherzustellen.');
    this.name = 'MissingHouseholdError';
  }
}

const MAX_ATTEMPTS = 4;

export const readHouseholdFile = async (store: DataStore, householdId: string): Promise<{ file: HouseholdFile; sha: string } | null> => {
  const remote = await store.read(householdPath(householdId));
  return remote === null ? null : { file: parseHouseholdFile(remote.text, householdId), sha: remote.sha };
};

/** Decrypts a file that was read; throws RollbackError if it is older than `minRevision`. */
export const openHouseholdFile = async (household: Household, file: HouseholdFile, sha: string, minRevision = 0): Promise<Synced> => {
  const content = await decryptHousehold(household.key, file);
  if (content.revision < minRevision) throw new RollbackError(content.revision, minRevision);
  return { ...content, sha, kdf: file.kdf };
};

export const loadHousehold = async (store: DataStore, household: Household, minRevision = 0): Promise<Synced | null> => {
  const remote = await readHouseholdFile(store, household.id);
  if (remote === null) return null;
  return openHouseholdFile(household, remote.file, remote.sha, minRevision);
};

const commitMessage = (householdId: string) => `Haushalt ${householdId} aktualisiert`;

/** Creates the household's file. Throws ConflictError if it exists already. */
export const createHousehold = async (store: DataStore, household: Household, kdf: KdfParams, plan: MealPlan, now: Date): Promise<Synced> => {
  const savedAt = now.toISOString();
  const revision = 1;
  const file = await encryptHousehold(household.key, kdf, household.id, { plan, savedAt, revision });
  const sha = await store.write(householdPath(household.id), serializeHouseholdFile(file), null, `Haushalt ${household.id} eingerichtet`);
  return { plan, savedAt, sha, kdf, revision };
};

export interface SaveResult {
  synced: Synced;
  /** True if changes made elsewhere were merged in. */
  merged: boolean;
}

export const saveHousehold = async (store: DataStore, household: Household, base: Synced, plan: MealPlan, now: Date): Promise<SaveResult> => {
  let current = base;
  let next = plan;
  let merged = false;
  for (let attempt = 1; ; attempt++) {
    const savedAt = now.toISOString();
    const revision = current.revision + 1;
    const file = await encryptHousehold(household.key, current.kdf, household.id, { plan: next, savedAt, revision });
    try {
      const sha = await store.write(householdPath(household.id), serializeHouseholdFile(file), current.sha, commitMessage(household.id));
      return { synced: { plan: next, savedAt, sha, kdf: current.kdf, revision }, merged };
    } catch (error) {
      if (!(error instanceof Error && error.name === 'ConflictError') || attempt >= MAX_ATTEMPTS) throw error;
      // An old version written back must not be merged into the plan.
      const latest = await loadHousehold(store, household, current.revision);
      if (latest === null) throw new MissingHouseholdError();
      next = mergePlans(current.plan, next, latest.plan);
      current = latest;
      merged = true;
    }
  }
};

/** An older version of the plan, from the repository's history. */
export const loadVersion = async (store: DataStore, household: Household, commitSha: string): Promise<{ plan: MealPlan; savedAt: string } | null> => {
  const text = await store.readAt(householdPath(household.id), commitSha);
  if (text === null) return null;
  return decryptHousehold(household.key, parseHouseholdFile(text, household.id));
};

// Repair: bring back the newest genuine version after the file was deleted, damaged or reset.

/** How many versions of the history are looked at when repairing. */
const MAX_REPAIR_VERSIONS = 200;
/** Every distinct set of key parameters costs a slow key derivation; a forged history must not make that endless. */
const MAX_KEY_DERIVATIONS = 3;

export interface Restorable {
  /** The file exactly as it was stored: written back unchanged. */
  text: string;
  household: Household;
  kdf: KdfParams;
  revision: number;
  savedAt: string;
}

/**
 * Searches the history for the version with the highest revision that opens
 * with the household's key. Old versions written back by someone else have a
 * lower revision, files they made up do not open at all. `keyFor` gives the
 * key for a file's parameters: the device's stored key, or one derived from
 * the passphrase; null if it has none for them.
 */
export const findRestorable = async (
  store: DataStore,
  householdId: string,
  keyFor: (kdf: KdfParams) => Promise<CryptoKey | null>,
): Promise<Restorable | null> => {
  const path = householdPath(householdId);
  const keys = new Map<string, Promise<CryptoKey | null>>();
  let best: Restorable | null = null;
  let seen = 0;
  for (let page = 1; seen < MAX_REPAIR_VERSIONS; page++) {
    const commits = await store.history(path, page);
    if (commits.length === 0) break;
    for (const commit of commits) {
      if (++seen > MAX_REPAIR_VERSIONS) break;
      const text = await store.readAt(path, commit.sha);
      if (text === null) continue;
      try {
        const file = parseHouseholdFile(text, householdId);
        const kdfId = `${file.kdf.iterations}:${file.kdf.salt}`;
        if (!keys.has(kdfId)) {
          if (keys.size >= MAX_KEY_DERIVATIONS) continue;
          keys.set(kdfId, keyFor(file.kdf));
        }
        const key = await keys.get(kdfId)!;
        if (key === null) continue;
        const household = { id: householdId, key };
        const content = await decryptHousehold(household.key, file);
        if (best === null || content.revision > best.revision) {
          best = { text, household, kdf: file.kdf, revision: content.revision, savedAt: content.savedAt };
        }
      } catch (error) {
        // Not a genuine version of this household: keep looking.
        if (!(error instanceof DecryptionError || error instanceof InvalidHouseholdFileError)) throw error;
      }
    }
  }
  return best;
};

/** Writes a version found by findRestorable back as the current file. */
export const restoreHousehold = async (store: DataStore, restorable: Restorable, currentSha: string | null): Promise<Synced> => {
  const sha = await store.write(householdPath(restorable.household.id), restorable.text, currentSha,
    `Haushalt ${restorable.household.id} wiederhergestellt`);
  const file = parseHouseholdFile(restorable.text, restorable.household.id);
  return openHouseholdFile(restorable.household, file, sha);
};
