import { describe, expect, it } from 'vitest';
import {
  addMeal,
  addSlot,
  findEntry,
  parseTags,
  removeMeal,
  removeSlot,
  setEntry,
  setSlotRule,
  swapEntries,
  togglePinned,
  validateMealPlan,
} from '../../src/domain';
import { MONDAY, testPlan } from '../fixtures';

describe('plan edits', () => {
  it('adds meals with fresh ids', () => {
    const plan = addMeal(testPlan, 'Suppe');
    expect(plan.meals.at(-1)).toMatchObject({ id: 'meal-9', name: 'Suppe', active: true });
  });

  it('removing a meal removes its entries so the plan stays valid', () => {
    const plan = setEntry(testPlan, MONDAY, 'slot-2', { kind: 'meal', mealId: 'meal-1' });
    const removed = removeMeal(plan, 'meal-1');
    expect(removed.entries).toHaveLength(0);
    expect(validateMealPlan(removed).ok).toBe(true);
  });

  it('removing a slot cleans up the week, meals and entries', () => {
    const plan = setEntry(testPlan, '2026-12-19', 'slot-1', { kind: 'leftovers' });
    const removed = removeSlot(plan, 'slot-1');
    expect(removed.settings.week.flat().some((r) => r.slotId === 'slot-1')).toBe(false);
    expect(removed.meals.find((m) => m.id === 'meal-8')!.slotIds).toEqual([]);
    expect(removed.entries).toHaveLength(0);
    expect(validateMealPlan(removed).ok).toBe(true);
  });

  it('switches slots on and off per weekday, in the order of the day', () => {
    const withSlot = addSlot(testPlan);
    const on = setSlotRule(setSlotRule(withSlot, 0, 'slot-1', 'quick'), 0, 'slot-3', 'normal');
    expect(on.settings.week[0]!.map((r) => r.slotId)).toEqual(['slot-1', 'slot-2', 'slot-3']);
    expect(setSlotRule(on, 0, 'slot-2', null).settings.week[0]!.map((r) => r.slotId)).toEqual(['slot-1', 'slot-3']);
  });

  it('swaps entries, also into an empty slot, and pins both', () => {
    let plan = setEntry(testPlan, MONDAY, 'slot-2', { kind: 'meal', mealId: 'meal-1' }, false);
    plan = setEntry(plan, '2026-12-15', 'slot-2', { kind: 'meal', mealId: 'meal-2' }, false);
    const swapped = swapEntries(plan, { date: MONDAY, slotId: 'slot-2' }, { date: '2026-12-15', slotId: 'slot-2' });
    expect(findEntry(swapped, MONDAY, 'slot-2')).toMatchObject({ mealId: 'meal-2', pinned: true });
    expect(findEntry(swapped, '2026-12-15', 'slot-2')).toMatchObject({ mealId: 'meal-1', pinned: true });

    const moved = swapEntries(plan, { date: MONDAY, slotId: 'slot-2' }, { date: '2026-12-20', slotId: 'slot-1' });
    expect(findEntry(moved, MONDAY, 'slot-2')).toBeUndefined();
    expect(findEntry(moved, '2026-12-20', 'slot-1')).toMatchObject({ mealId: 'meal-1' });
  });

  it('pins and unpins, and clears a slot', () => {
    const plan = setEntry(testPlan, MONDAY, 'slot-2', { kind: 'meal', mealId: 'meal-1' }, false);
    expect(findEntry(togglePinned(plan, MONDAY, 'slot-2'), MONDAY, 'slot-2')!.pinned).toBe(true);
    expect(setEntry(plan, MONDAY, 'slot-2', null).entries).toHaveLength(0);
  });

  it('parses tags', () => {
    expect(parseTags(' vegetarisch, Fisch,, vegetarisch ,')).toEqual(['vegetarisch', 'Fisch']);
  });
});

describe('validation', () => {
  it('rejects entries that point nowhere, duplicates and bad numbers', () => {
    const broken = {
      ...testPlan,
      settings: { ...testPlan.settings, horizonDays: 0 },
      entries: [
        { date: MONDAY, slotId: 'slot-2', kind: 'meal', mealId: 'meal-99', pinned: false },
        { date: MONDAY, slotId: 'slot-2', kind: 'out', mealId: null, pinned: true },
        { date: '2026-13-01', slotId: 'slot-9', kind: 'out', mealId: 'meal-1', pinned: true },
      ],
    };
    const result = validateMealPlan(broken);
    expect(result.ok).toBe(false);
    if (!result.ok) {
      const paths = result.issues.map((i) => i.path);
      expect(paths).toEqual(expect.arrayContaining([
        'settings.horizonDays', 'entries.0.mealId', 'entries.1', 'entries.2.date', 'entries.2.slotId', 'entries.2.mealId',
      ]));
    }
  });

  it('requires a name for every meal', () => {
    const plan = { ...testPlan, meals: [{ ...testPlan.meals[0]!, name: '  ' }] };
    const result = validateMealPlan(plan);
    expect(result.ok ? [] : result.issues.map((i) => i.path)).toContain('meals.0.name');
  });
});
