import { describe, expect, it } from 'vitest';
import {
  addDays,
  createExamplePlan,
  daysBetween,
  effortRank,
  mealStatus,
  rankMeals,
  rerollSlot,
  rulesForDate,
  setEntry,
  suggestPlan,
  validateMealPlan,
  type MealPlan,
} from '../../src/domain';
import { largePlan, MONDAY, testPlan } from '../fixtures';

const mealOf = (plan: MealPlan, id: string | null) => plan.meals.find((m) => m.id === id)!;

describe('suggestPlan', () => {
  const plan = suggestPlan(largePlan, MONDAY, 1);

  it('fills every planned slot of the horizon with a valid plan', () => {
    const expected = Array.from({ length: 14 }, (_, i) => rulesForDate(plan, addDays(MONDAY, i)).length).reduce((a, b) => a + b);
    expect(plan.entries).toHaveLength(expected);
    expect(plan.entries.every((e) => !e.pinned && e.kind === 'meal')).toBe(true);
    expect(validateMealPlan(plan).ok).toBe(true);
  });

  it('respects the effort allowed on each day and the slots a meal fits', () => {
    for (const entry of plan.entries) {
      const rule = rulesForDate(plan, entry.date).find((r) => r.slotId === entry.slotId)!;
      const meal = mealOf(plan, entry.mealId);
      expect(effortRank(meal.effort)).toBeLessThanOrEqual(effortRank(rule.maxEffort));
      if (meal.slotIds.length > 0) expect(meal.slotIds).toContain(entry.slotId);
    }
  });

  it('does not repeat a meal within the minimum distance', () => {
    for (const meal of plan.meals) {
      const dates = plan.entries.filter((e) => e.mealId === meal.id).map((e) => e.date).sort();
      dates.slice(1).forEach((date, i) => {
        expect(daysBetween(dates[i]!, date)).toBeGreaterThanOrEqual(plan.settings.minRepeatDays);
      });
    }
  });

  it('keeps pinned entries, eating out and the past, but replaces earlier suggestions', () => {
    let edited = setEntry(plan, MONDAY, 'slot-2', { kind: 'meal', mealId: 'meal-4' });
    edited = setEntry(edited, addDays(MONDAY, 1), 'slot-2', { kind: 'out' });
    edited = setEntry(edited, addDays(MONDAY, -1), 'slot-2', { kind: 'meal', mealId: 'meal-1' }, false);
    const again = suggestPlan(edited, MONDAY, 2);
    expect(again.entries).toContainEqual({ date: MONDAY, slotId: 'slot-2', kind: 'meal', mealId: 'meal-4', pinned: true });
    expect(again.entries).toContainEqual({ date: addDays(MONDAY, 1), slotId: 'slot-2', kind: 'out', mealId: null, pinned: true });
    expect(again.entries).toContainEqual({ date: addDays(MONDAY, -1), slotId: 'slot-2', kind: 'meal', mealId: 'meal-1', pinned: false });
  });

  it('is reproducible for the same seed', () => {
    expect(suggestPlan(testPlan, MONDAY, 7)).toEqual(suggestPlan(testPlan, MONDAY, 7));
  });

  it('leaves slots open rather than repeating meals too soon', () => {
    const small = suggestPlan(testPlan, MONDAY, 1);
    const slots = Array.from({ length: 14 }, (_, i) => rulesForDate(small, addDays(MONDAY, i)).length).reduce((a, b) => a + b);
    expect(small.entries.length).toBeLessThanOrEqual(slots);
    expect(validateMealPlan(small).ok).toBe(true);
  });

  it('brings rare meals back only once they are due', () => {
    // Fondue was last cooked 2026-11-20 (rare ≈ 75 days): under half its interval by 27.12., due again in January.
    const fondue = (p: MealPlan) => p.entries.filter((e) => e.mealId === 'meal-5').length;
    expect(fondue(suggestPlan(testPlan, MONDAY, 1))).toBe(0);
    const january = suggestPlan(testPlan, '2027-01-18', 1);
    expect(fondue(january)).toBe(1);
  });

  it('skips paused meals and leaves slots empty when nothing fits', () => {
    const paused: MealPlan = { ...testPlan, meals: testPlan.meals.map((m) => ({ ...m, active: m.id === 'meal-4' })) };
    const result = suggestPlan(paused, MONDAY, 1);
    // Only Lasagne is active: it fits only slots that allow elaborate meals, at most once within the minimum distance.
    expect(result.entries.every((e) => e.mealId === 'meal-4')).toBe(true);
    expect(result.entries.length).toBeLessThanOrEqual(3);
  });

  it('prefers meals that are overdue', () => {
    const rule = { slotId: 'slot-2', maxEffort: 'normal' as const };
    const history: MealPlan = {
      ...testPlan,
      entries: [
        { date: addDays(MONDAY, -2), slotId: 'slot-2', kind: 'meal', mealId: 'meal-1', pinned: false },
        { date: addDays(MONDAY, -20), slotId: 'slot-2', kind: 'meal', mealId: 'meal-2', pinned: false },
      ],
    };
    const ranked = rankMeals(history, history.entries, MONDAY, rule).map((s) => s.meal.id);
    expect(ranked).not.toContain('meal-1'); // too recent
    expect(ranked[0]).toBe('meal-2'); // 20 days for a weekly meal
  });

  it('works with the example repertoire', () => {
    const result = suggestPlan(createExamplePlan(), MONDAY, 3);
    expect(result.entries.length).toBeGreaterThan(14);
    expect(validateMealPlan(result).ok).toBe(true);
  });
});

describe('rerollSlot', () => {
  it('picks a different meal and keeps it as a suggestion', () => {
    const plan = suggestPlan(largePlan, MONDAY, 1);
    const before = plan.entries.find((e) => e.date === MONDAY && e.slotId === 'slot-2')!;
    const after = rerollSlot(plan, { date: MONDAY, slotId: 'slot-2' }, 5).entries.find((e) => e.date === MONDAY && e.slotId === 'slot-2')!;
    expect(after.mealId).not.toBe(before.mealId);
    expect(after.pinned).toBe(false);
  });
});

describe('mealStatus', () => {
  it('derives the last and next serving from the plan', () => {
    const plan: MealPlan = {
      ...testPlan,
      entries: [
        { date: addDays(MONDAY, -10), slotId: 'slot-2', kind: 'meal', mealId: 'meal-3', pinned: true },
        { date: addDays(MONDAY, 3), slotId: 'slot-2', kind: 'meal', mealId: 'meal-3', pinned: false },
      ],
    };
    const status = mealStatus(plan, mealOf(plan, 'meal-3'), MONDAY);
    expect(status).toMatchObject({ lastEaten: addDays(MONDAY, -10), daysSince: 10, nextPlanned: addDays(MONDAY, 3), timesEaten: 1 });
    expect(mealStatus(plan, mealOf(plan, 'meal-5'), MONDAY).lastEaten).toBe('2026-11-20');
    expect(mealStatus(plan, mealOf(plan, 'meal-1'), MONDAY).dueRatio).toBeNull();
  });
});
