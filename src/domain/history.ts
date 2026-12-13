import { daysBetween, type IsoDate } from './dates';
import { FREQUENCY_DAYS } from './labels';
import type { Meal, MealPlan } from './mealPlan';

/** Where a meal stands: when it was last eaten, when it is planned next and how overdue it is. */
export interface MealStatus {
  mealId: string;
  /** Last day before today it was eaten (from the plan or `lastCooked`). */
  lastEaten: IsoDate | null;
  daysSince: number | null;
  /** Next planned day from today on. */
  nextPlanned: IsoDate | null;
  /** Days since divided by the target interval: 1 means due now, above 1 overdue. Null if never eaten. */
  dueRatio: number | null;
  /** Times eaten according to the plan, before today. */
  timesEaten: number;
}

/** Every day a meal appears in the plan, plus its `lastCooked` date. */
export const mealDates = (plan: MealPlan, meal: Meal): IsoDate[] => {
  const dates = plan.entries.filter((e) => e.kind === 'meal' && e.mealId === meal.id).map((e) => e.date);
  return meal.lastCooked === null ? dates : [...dates, meal.lastCooked];
};

export const mealStatus = (plan: MealPlan, meal: Meal, today: IsoDate): MealStatus => {
  const entryDates = plan.entries.filter((e) => e.kind === 'meal' && e.mealId === meal.id).map((e) => e.date);
  const past = [...entryDates.filter((d) => d < today), ...(meal.lastCooked !== null && meal.lastCooked < today ? [meal.lastCooked] : [])];
  const future = entryDates.filter((d) => d >= today).sort();
  const lastEaten = past.length > 0 ? past.reduce((a, b) => (a > b ? a : b)) : null;
  const daysSince = lastEaten === null ? null : daysBetween(lastEaten, today);
  return {
    mealId: meal.id,
    lastEaten,
    daysSince,
    nextPlanned: future[0] ?? null,
    dueRatio: daysSince === null ? null : daysSince / FREQUENCY_DAYS[meal.frequency],
    timesEaten: entryDates.filter((d) => d < today).length,
  };
};

export const mealStatuses = (plan: MealPlan, today: IsoDate): Map<string, MealStatus> =>
  new Map(plan.meals.map((meal) => [meal.id, mealStatus(plan, meal, today)]));
