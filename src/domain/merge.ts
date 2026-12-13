import type { Meal, MealPlan, PlanEntry } from './mealPlan';
import { sortEntries } from './planEdits';

/**
 * Combines two people's changes to the same plan (three-way merge).
 * `base` is the state both started from. Per meal, per plan slot and for the
 * settings: what only one side changed is taken from that side; if both
 * changed the same thing, `mine` wins. References that no longer exist
 * afterwards (e.g. an entry for a meal the other person removed) are dropped.
 */

const same = (a: unknown, b: unknown) => JSON.stringify(a) === JSON.stringify(b);

const pick = <T>(base: T | undefined, mine: T | undefined, theirs: T | undefined): T | undefined =>
  same(mine, base) ? theirs : mine;

const mergeKeyed = <T>(base: T[], mine: T[], theirs: T[], key: (item: T) => string): T[] => {
  const byKey = (list: T[]) => new Map(list.map((item) => [key(item), item]));
  const [b, m, t] = [byKey(base), byKey(mine), byKey(theirs)];
  // Their order first, then what only exists on my side, in my order.
  const keys = [...new Set([...theirs.map(key), ...mine.map(key)])];
  return keys.flatMap((k) => {
    const item = pick(b.get(k), m.get(k), t.get(k));
    return item === undefined ? [] : [item];
  });
};

/** Drops anything that points to a meal or slot that does not exist. */
export const removeDanglingReferences = (plan: MealPlan): MealPlan => {
  const slotIds = new Set(plan.settings.slots.map((s) => s.id));
  const mealIds = new Set(plan.meals.map((m) => m.id));
  const seen = new Set<string>();
  return {
    meals: plan.meals.map((meal) => ({ ...meal, slotIds: meal.slotIds.filter((id) => slotIds.has(id)) })),
    settings: { ...plan.settings, week: plan.settings.week.map((rules) => rules.filter((r) => slotIds.has(r.slotId))) },
    entries: plan.entries.filter((e) => {
      const key = `${e.date}|${e.slotId}`;
      const keep = slotIds.has(e.slotId) && (e.kind !== 'meal' || (e.mealId !== null && mealIds.has(e.mealId))) && !seen.has(key);
      seen.add(key);
      return keep;
    }),
  };
};

export const mergePlans = (base: MealPlan, mine: MealPlan, theirs: MealPlan): MealPlan => {
  const merged: MealPlan = {
    meals: mergeKeyed<Meal>(base.meals, mine.meals, theirs.meals, (m) => m.id),
    settings: pick(base.settings, mine.settings, theirs.settings) ?? mine.settings,
    entries: mergeKeyed<PlanEntry>(base.entries, mine.entries, theirs.entries, (e) => `${e.date}|${e.slotId}`),
  };
  const clean = removeDanglingReferences(merged);
  return { ...clean, entries: sortEntries(clean, clean.entries) };
};
