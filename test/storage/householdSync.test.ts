import { describe, expect, it } from 'vitest';
import { addMeal, setEntry, updateMeal } from '../../src/domain';
import { DecryptionError, deriveKey, newKdfParams, type KdfParams } from '../../src/storage/crypto';
import { ConflictError, memoryStore, type DataStore } from '../../src/storage/github';
import { encryptHousehold, householdPath, InvalidHouseholdFileError, serializeHouseholdFile } from '../../src/storage/householdFile';
import {
  createHousehold,
  findRestorable,
  loadHousehold,
  loadVersion,
  restoreHousehold,
  RollbackError,
  saveHousehold,
} from '../../src/storage/householdSync';
import { MONDAY, testPlan } from '../fixtures';

const now = new Date('2026-12-13T10:00:00Z');
const ID = '0123456789abcdef';
const OTHER = 'fedcba9876543210';

/** Few iterations keep the tests fast; the app uses 600 000. */
const setup = async (id = ID, passphrase = 'geheim') => {
  const kdf = newKdfParams(1000);
  return { kdf, household: { id, key: await deriveKey(passphrase, kdf) } };
};

describe('household storage', () => {
  it('stores the plan encrypted and reads it back', async () => {
    const store = memoryStore();
    const { kdf, household } = await setup();
    await createHousehold(store, household, kdf, testPlan, now);
    const stored = (await store.read(householdPath(ID)))!.text;
    expect(stored).not.toContain('Lasagne');
    expect((await loadHousehold(store, household))!.plan).toEqual(testPlan);
  });

  it('cannot be read with a wrong passphrase', async () => {
    const store = memoryStore();
    const { kdf, household } = await setup();
    await createHousehold(store, household, kdf, testPlan, now);
    const wrong = { id: ID, key: await deriveKey('falsch', kdf) };
    await expect(loadHousehold(store, wrong)).rejects.toBeInstanceOf(DecryptionError);
  });

  it('rejects a file copied from another household', async () => {
    const store = memoryStore();
    const { kdf, household } = await setup();
    await createHousehold(store, household, kdf, testPlan, now);
    const copied = (await store.read(householdPath(ID)))!.text;
    await store.write(householdPath(OTHER), copied, null, '');
    await expect(loadHousehold(store, { id: OTHER, key: household.key })).rejects.toBeInstanceOf(InvalidHouseholdFileError);
    const relabelled = copied.replace(ID, OTHER);
    await store.write(householdPath(OTHER), relabelled, (await store.read(householdPath(OTHER)))!.sha, '');
    await expect(loadHousehold(store, { id: OTHER, key: household.key })).rejects.toBeInstanceOf(DecryptionError);
  });

  it('does not create a household twice', async () => {
    const store = memoryStore();
    const { kdf, household } = await setup();
    await createHousehold(store, household, kdf, testPlan, now);
    await expect(createHousehold(store, household, kdf, testPlan, now)).rejects.toBeInstanceOf(ConflictError);
  });

  it('merges changes made on two devices at the same time', async () => {
    const store = memoryStore();
    const { kdf, household } = await setup();
    const base = await createHousehold(store, household, kdf, testPlan, now);

    // Device A plans Monday and saves first.
    const planA = setEntry(base.plan, MONDAY, 'slot-2', { kind: 'meal', mealId: 'meal-1' });
    await saveHousehold(store, household, base, planA, now);

    // Device B, still on the old state, adds a meal and renames another.
    const planB = updateMeal(addMeal(base.plan, 'Suppe'), 'meal-2', { name: 'Thai-Curry' });
    const result = await saveHousehold(store, household, base, planB, now);

    expect(result.merged).toBe(true);
    const latest = (await loadHousehold(store, household))!.plan;
    expect(latest.entries).toHaveLength(1);
    expect(latest.meals.map((m) => m.name)).toContain('Suppe');
    expect(latest.meals.find((m) => m.id === 'meal-2')!.name).toBe('Thai-Curry');
    expect(store.files.get(householdPath(ID))).toHaveLength(3);
  });

  it('keeps every version readable', async () => {
    const store = memoryStore();
    const { kdf, household } = await setup();
    const first = await createHousehold(store, household, kdf, testPlan, now);
    await saveHousehold(store, household, first, addMeal(testPlan, 'Suppe'), now);
    const [newest, oldest] = await store.history(householdPath(ID));
    expect((await loadVersion(store, household, oldest!.sha))!.plan).toEqual(testPlan);
    expect((await loadVersion(store, household, newest!.sha))!.plan.meals).toHaveLength(testPlan.meals.length + 1);
  });
});

describe('protection against old or forged files', () => {
  const PATH = householdPath(ID);

  /** Three saves: revisions 1, 2, 3. */
  const threeVersions = async () => {
    const store = memoryStore();
    const { kdf, household } = await setup();
    const v1 = await createHousehold(store, household, kdf, testPlan, now);
    const v2 = (await saveHousehold(store, household, v1, addMeal(testPlan, 'Suppe'), now)).synced;
    const v3 = (await saveHousehold(store, household, v2, addMeal(v2.plan, 'Pizza'), now)).synced;
    const texts = store.files.get(PATH)!.map((f) => f.text);
    return { store, kdf, household, v1, v2, v3, texts };
  };

  /** Writes text as the newest version, like someone with a token. */
  const overwrite = async (store: DataStore, text: string) => store.write(PATH, text, (await store.read(PATH))!.sha, '');

  const keyOf = (key: CryptoKey, salt: string) => async (kdf: KdfParams) => (kdf.salt === salt ? key : null);

  it('counts the revision up with every save', async () => {
    const { v1, v2, v3 } = await threeVersions();
    expect([v1.revision, v2.revision, v3.revision]).toEqual([1, 2, 3]);
  });

  it('rejects an old version written back', async () => {
    const { store, household, v3, texts } = await threeVersions();
    await overwrite(store, texts[0]!);
    await expect(loadHousehold(store, household, v3.revision)).rejects.toBeInstanceOf(RollbackError);
    // Without knowing the newer revision the old file still opens: the check needs what the device has seen.
    expect((await loadHousehold(store, household))!.revision).toBe(1);
  });

  it('does not merge an old version written back while saving', async () => {
    const { store, household, v3, texts } = await threeVersions();
    await overwrite(store, texts[0]!);
    await expect(saveHousehold(store, household, v3, addMeal(v3.plan, 'Rösti'), now)).rejects.toBeInstanceOf(RollbackError);
  });

  it('treats files from before the counter as revision 0', async () => {
    const store = memoryStore();
    const { kdf, household } = await setup();
    const legacy = await encryptHousehold(household.key, kdf, ID, { plan: testPlan, savedAt: '' } as never);
    await store.write(PATH, serializeHouseholdFile(legacy), null, '');
    expect((await loadHousehold(store, household))!.revision).toBe(0);
  });

  it('restores the newest genuine version after a rollback', async () => {
    const { store, kdf, household, v3, texts } = await threeVersions();
    await overwrite(store, texts[0]!);
    const found = (await findRestorable(store, ID, keyOf(household.key, kdf.salt)))!;
    expect(found.revision).toBe(3);
    const restored = await restoreHousehold(store, found, (await store.read(PATH))!.sha);
    expect(restored.plan).toEqual(v3.plan);
    expect((await loadHousehold(store, household, 3))!.revision).toBe(3);
  });

  it('ignores files made with another passphrase and broken files', async () => {
    const { store, kdf, household, texts } = await threeVersions();
    const intruder = await setup(ID, 'fremd');
    const forged = await encryptHousehold(intruder.household.key, intruder.kdf, ID, { plan: testPlan, savedAt: '', revision: 99 });
    await overwrite(store, serializeHouseholdFile(forged));
    await overwrite(store, '{ kaputt');
    const found = (await findRestorable(store, ID, keyOf(household.key, kdf.salt)))!;
    expect(found.text).toBe(texts[2]);
  });

  it('restores a deleted file with the passphrase alone', async () => {
    const { store, v3 } = await threeVersions();
    // GitHub: the file is gone, its history remains.
    const deleted: DataStore = { ...store, read: async () => null };
    const derive = (kdf: KdfParams) => deriveKey('geheim', kdf);
    const found = (await findRestorable(deleted, ID, derive))!;
    expect(found.revision).toBe(3);
    const restored = await restoreHousehold(store, found, (await store.read(PATH))!.sha);
    expect(restored.plan).toEqual(v3.plan);
  });

  it('finds nothing with a wrong passphrase', async () => {
    const { store } = await threeVersions();
    expect(await findRestorable(store, ID, (kdf) => deriveKey('falsch', kdf))).toBeNull();
  });
});
