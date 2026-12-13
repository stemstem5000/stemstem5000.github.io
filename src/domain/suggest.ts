import { addDays, dateRange, daysBetween, weekdayIndex, type IsoDate } from './dates';
import { mealDates } from './history';
import { effortRank, FREQUENCY_DAYS } from './labels';
import type { Meal, MealPlan, PlanEntry, SlotRule } from './mealPlan';
import { sortEntries, type SlotRef } from './planEdits';

/**
 * The suggestion: fills the open slots of the coming days from the repertoire.
 *
 * For every open slot (in date order) each fitting meal gets a score: the
 * distance in days to its nearest serving (past or planned) divided by its
 * target interval. A meal whose time has come scores about 1, an overdue one
 * more. Meals that were served too recently (within the minimum distance or
 * less than half their interval ago), need more effort than the day allows or
 * don't fit the slot are left out; if nothing is left, the slot stays open. Sharing a tag with a meal on a
 * neighbouring day lowers the score, a little randomness keeps plans varied.
 * The best score wins.
 */

/** Small, seedable random number generator (mulberry32), so suggestions are reproducible in tests. */
export const createRandom = (seed: number): (() => number) => {
  let state = seed >>> 0;
  return () => {
    state = (state + 0x6d2b79f5) >>> 0;
    let t = state;
    t = Math.imul(t ^ (t >>> 15), t | 1);
    t ^= t + Math.imul(t ^ (t >>> 7), t | 61);
    return ((t ^ (t >>> 14)) >>> 0) / 4294967296;
  };
};

/** Score of a meal that was never eaten: a bit more than «due», so new meals get tried. */
const NEVER_EATEN_SCORE = 1.25;
/** A meal is suggested again at the earliest after half its interval, so rare meals stay rare. */
const MIN_SCORE = 0.5;
const TAG_PENALTY = 0.75;
const JITTER = 0.3;

/** The slots planned on a day: those of the weekday rule. */
export const rulesForDate = (plan: MealPlan, date: IsoDate): SlotRule[] => plan.settings.week[weekdayIndex(date)] ?? [];

export interface ScoredMeal {
  meal: Meal;
  score: number;
}

/**
 * Meals that may go into a slot, best first, without randomness.
 * `entries` is the plan as it stands, without the slot itself. Not `strict`
 * also allows meals that are less than half their interval ago (still never
 * within the minimum distance), for when the user asks for an alternative.
 */
export const rankMeals = (plan: MealPlan, entries: PlanEntry[], date: IsoDate, rule: SlotRule, strict = true): ScoredMeal[] => {
  const others: MealPlan = { ...plan, entries };
  const neighbours = entries.filter((e) => e.kind === 'meal' && Math.abs(daysBetween(date, e.date)) === 1);
  const neighbourTags = neighbours.flatMap((e) => plan.meals.find((m) => m.id === e.mealId)?.tags ?? []);

  return plan.meals
    .filter((meal) => meal.active)
    .filter((meal) => meal.slotIds.length === 0 || meal.slotIds.includes(rule.slotId))
    .filter((meal) => effortRank(meal.effort) <= effortRank(rule.maxEffort))
    .flatMap((meal) => {
      const dates = mealDates(others, meal);
      const distance = dates.length === 0 ? null : Math.min(...dates.map((d) => Math.abs(daysBetween(date, d))));
      if (distance !== null && distance < Math.max(1, plan.settings.minRepeatDays)) return [];
      const base = distance === null ? NEVER_EATEN_SCORE : distance / FREQUENCY_DAYS[meal.frequency];
      if (strict && base < MIN_SCORE) return [];
      const sharedTags = meal.tags.filter((t) => neighbourTags.includes(t)).length;
      return [{ meal, score: base * TAG_PENALTY ** sharedTags }];
    })
    .sort((a, b) => b.score - a.score);
};

const pick = (ranked: ScoredMeal[], random: () => number): Meal | undefined => {
  let best: ScoredMeal | undefined;
  for (const candidate of ranked) {
    const score = candidate.score * (1 - JITTER / 2 + JITTER * random());
    if (best === undefined || score > best.score) best = { meal: candidate.meal, score };
  }
  return best?.meal;
};

/** The dates the plan shows from today on. */
export const planDates = (plan: MealPlan, today: IsoDate): IsoDate[] => dateRange(today, plan.settings.horizonDays);

/**
 * Suggests meals for every slot from today to the end of the horizon that is
 * empty or holds an earlier, unpinned suggestion. Pinned entries, eating out,
 * leftovers and the past are kept.
 */
export const suggestPlan = (plan: MealPlan, today: IsoDate, seed: number): MealPlan => {
  const random = createRandom(seed);
  const end = addDays(today, plan.settings.horizonDays);
  const replaceable = (e: PlanEntry) => e.date >= today && e.date < end && e.kind === 'meal' && !e.pinned;
  let entries = plan.entries.filter((e) => !replaceable(e));

  for (const date of planDates(plan, today)) {
    for (const rule of rulesForDate(plan, date)) {
      if (entries.some((e) => e.date === date && e.slotId === rule.slotId)) continue;
      const meal = pick(rankMeals(plan, entries, date, rule), random);
      if (meal) entries = [...entries, { date, slotId: rule.slotId, kind: 'meal', mealId: meal.id, pinned: false }];
    }
  }
  return { ...plan, entries: sortEntries(plan, entries) };
};

/**
 * Suggests a different meal for one slot. The new choice stays a suggestion
 * (unpinned). If no meal is due, one that is not quite due yet is taken.
 * Returns the very same plan object if nothing else fits.
 */
export const rerollSlot = (plan: MealPlan, slot: SlotRef, seed: number): MealPlan => {
  const current = plan.entries.find((e) => e.date === slot.date && e.slotId === slot.slotId);
  const entries = plan.entries.filter((e) => e !== current);
  const rule = rulesForDate(plan, slot.date).find((r) => r.slotId === slot.slotId) ?? { slotId: slot.slotId, maxEffort: 'elaborate' };
  const others = (strict: boolean) =>
    rankMeals(plan, entries, slot.date, rule, strict).filter((s) => s.meal.id !== current?.mealId);
  const strictRanked = others(true);
  const meal = pick(strictRanked.length > 0 ? strictRanked : others(false), createRandom(seed));
  if (meal === undefined) return plan;
  const entry: PlanEntry = { date: slot.date, slotId: slot.slotId, kind: 'meal', mealId: meal.id, pinned: false };
  return { ...plan, entries: sortEntries(plan, [...entries, entry]) };
};
