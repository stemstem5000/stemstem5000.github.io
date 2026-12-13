import { mergePlans, type MealPlan } from '../domain';
import type { KdfParams } from './crypto';
import type { DataStore } from './github';
import { decryptHousehold, encryptHousehold, householdPath, parseHouseholdFile, serializeHouseholdFile, type HouseholdFile } from './householdFile';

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
}

export interface Household {
  id: string;
  key: CryptoKey;
}

const MAX_ATTEMPTS = 4;

export const readHouseholdFile = async (store: DataStore, householdId: string): Promise<{ file: HouseholdFile; sha: string } | null> => {
  const remote = await store.read(householdPath(householdId));
  return remote === null ? null : { file: parseHouseholdFile(remote.text, householdId), sha: remote.sha };
};

export const loadHousehold = async (store: DataStore, household: Household): Promise<Synced | null> => {
  const remote = await readHouseholdFile(store, household.id);
  if (remote === null) return null;
  const content = await decryptHousehold(household.key, remote.file);
  return { plan: content.plan, savedAt: content.savedAt, sha: remote.sha, kdf: remote.file.kdf };
};

const commitMessage = (householdId: string) => `Haushalt ${householdId} aktualisiert`;

/** Creates the household's file. Throws ConflictError if it exists already. */
export const createHousehold = async (store: DataStore, household: Household, kdf: KdfParams, plan: MealPlan, now: Date): Promise<Synced> => {
  const savedAt = now.toISOString();
  const file = await encryptHousehold(household.key, kdf, household.id, { plan, savedAt });
  const sha = await store.write(householdPath(household.id), serializeHouseholdFile(file), null, `Haushalt ${household.id} eingerichtet`);
  return { plan, savedAt, sha, kdf };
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
    const file = await encryptHousehold(household.key, current.kdf, household.id, { plan: next, savedAt });
    try {
      const sha = await store.write(householdPath(household.id), serializeHouseholdFile(file), current.sha, commitMessage(household.id));
      return { synced: { plan: next, savedAt, sha, kdf: current.kdf }, merged };
    } catch (error) {
      if (!(error instanceof Error && error.name === 'ConflictError') || attempt >= MAX_ATTEMPTS) throw error;
      const latest = await loadHousehold(store, household);
      if (latest === null) throw error;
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
