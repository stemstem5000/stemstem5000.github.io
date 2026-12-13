import { describe, expect, it } from 'vitest';
import { addMeal, mergePlans, removeMeal, removeSlot, setEntry, setPlanningOptions, updateMeal } from '../../src/domain';
import { MONDAY, testPlan } from '../fixtures';

describe('mergePlans', () => {
  it('takes changes from both sides', () => {
    const mine = setEntry(testPlan, MONDAY, 'slot-2', { kind: 'meal', mealId: 'meal-1' });
    const theirs = setPlanningOptions(addMeal(testPlan, 'Suppe'), { horizonDays: 21 });
    const merged = mergePlans(testPlan, mine, theirs);
    expect(merged.entries).toHaveLength(1);
    expect(merged.meals.at(-1)!.name).toBe('Suppe');
    expect(merged.settings.horizonDays).toBe(21);
  });

  it('prefers my change when both changed the same thing', () => {
    const mine = updateMeal(testPlan, 'meal-1', { name: 'Meine Pasta' });
    const theirs = updateMeal(testPlan, 'meal-1', { name: 'Ihre Pasta' });
    expect(mergePlans(testPlan, mine, theirs).meals[0]!.name).toBe('Meine Pasta');
    const slotMine = setEntry(testPlan, MONDAY, 'slot-2', { kind: 'out' });
    const slotTheirs = setEntry(testPlan, MONDAY, 'slot-2', { kind: 'leftovers' });
    expect(mergePlans(testPlan, slotMine, slotTheirs).entries[0]!.kind).toBe('out');
  });

  it('keeps deletions from the other side and drops what points to deleted things', () => {
    const mine = setEntry(setEntry(testPlan, MONDAY, 'slot-2', { kind: 'meal', mealId: 'meal-1' }), '2026-12-19', 'slot-1', { kind: 'leftovers' });
    const theirs = removeSlot(removeMeal(testPlan, 'meal-1'), 'slot-1');
    const merged = mergePlans(testPlan, mine, theirs);
    expect(merged.meals.some((m) => m.id === 'meal-1')).toBe(false);
    expect(merged.entries).toHaveLength(0);
    expect(merged.settings.slots).toHaveLength(1);
  });
});
