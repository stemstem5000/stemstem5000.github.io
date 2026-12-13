import { describe, expect, it } from 'vitest';
import { addMeal, setEntry, updateMeal } from '../../src/domain';
import { DecryptionError, deriveKey, newKdfParams } from '../../src/storage/crypto';
import { ConflictError, memoryStore } from '../../src/storage/github';
import { householdPath, InvalidHouseholdFileError } from '../../src/storage/householdFile';
import { createHousehold, loadHousehold, loadVersion, saveHousehold } from '../../src/storage/householdSync';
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
