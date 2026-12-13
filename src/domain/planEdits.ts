import type { IsoDate } from './dates';
import type { Effort, EntryKind, Meal, MealPlan, PlanEntry, Settings, SharedRecipe, Slot } from './mealPlan';

/** Immutable edit operations on a meal plan. */

/** Default day: lunch and dinner, simple meals during the week, more time on weekends. */
export const createDefaultSettings = (): Settings => {
  const lunch = 'slot-1';
  const dinner = 'slot-2';
  const weekday = [{ slotId: dinner, maxEffort: 'normal' as Effort }];
  return {
    slots: [{ id: lunch, name: 'Mittag' }, { id: dinner, name: 'Abend' }],
    week: [
      weekday, weekday, weekday, weekday, weekday,
      [{ slotId: lunch, maxEffort: 'quick' }, { slotId: dinner, maxEffort: 'elaborate' }],
      [{ slotId: lunch, maxEffort: 'elaborate' }, { slotId: dinner, maxEffort: 'quick' }],
    ],
    horizonDays: 14,
    minRepeatDays: 5,
  };
};

export const createEmptyPlan = (): MealPlan => ({ meals: [], settings: createDefaultSettings(), entries: [] });

const allIds = (plan: MealPlan): Set<string> =>
  new Set([...plan.meals.map((m) => m.id), ...plan.settings.slots.map((s) => s.id)]);

/** A fresh id with the given prefix that is not used anywhere in the plan. */
export const nextId = (plan: MealPlan, prefix: string): string => {
  const ids = allIds(plan);
  let n = 1;
  while (ids.has(`${prefix}-${n}`)) n++;
  return `${prefix}-${n}`;
};

const move = <T>(list: T[], index: number, delta: number): T[] => {
  const target = index + delta;
  if (index < 0 || target < 0 || target >= list.length) return list;
  const copy = [...list];
  [copy[index], copy[target]] = [copy[target]!, copy[index]!];
  return copy;
};

/** Entries sorted by date and then by the order of the slots during the day. */
export const sortEntries = (plan: MealPlan, entries: PlanEntry[]): PlanEntry[] => {
  const slotOrder = new Map(plan.settings.slots.map((s, i) => [s.id, i]));
  return [...entries].sort((a, b) =>
    a.date.localeCompare(b.date) || (slotOrder.get(a.slotId) ?? 0) - (slotOrder.get(b.slotId) ?? 0));
};

// Meals

export const createMeal = (plan: MealPlan, name = 'Neues Gericht'): Meal => ({
  id: nextId(plan, 'meal'),
  name,
  frequency: 'regular',
  effort: 'normal',
  tags: [],
  slotIds: [],
  active: true,
  lastCooked: null,
  note: '',
  ingredients: '',
  recipe: '',
  photoId: null,
  source: null,
  published: null,
});

export const addMeal = (plan: MealPlan, name?: string): MealPlan => ({
  ...plan,
  meals: [...plan.meals, createMeal(plan, name)],
});

export const updateMeal = (plan: MealPlan, id: string, changes: Partial<Omit<Meal, 'id'>>): MealPlan => ({
  ...plan,
  meals: plan.meals.map((meal) => (meal.id === id ? { ...meal, ...changes } : meal)),
});

/** Removes a meal together with every plan entry that uses it, past ones included. */
export const removeMeal = (plan: MealPlan, id: string): MealPlan => ({
  ...plan,
  meals: plan.meals.filter((meal) => meal.id !== id),
  entries: plan.entries.filter((entry) => entry.mealId !== id),
});

export const moveMeal = (plan: MealPlan, id: string, delta: number): MealPlan => ({
  ...plan,
  meals: move(plan.meals, plan.meals.findIndex((m) => m.id === id), delta),
});

/** Splits a comma-separated input into clean, unique tags. */
export const parseTags = (input: string): string[] =>
  [...new Set(input.split(',').map((t) => t.trim()).filter((t) => t !== ''))];

// Slots and the week

const updateSettings = (plan: MealPlan, change: (settings: Settings) => Settings): MealPlan => ({
  ...plan,
  settings: change(plan.settings),
});

export const setPlanningOptions = (plan: MealPlan, changes: Partial<Pick<Settings, 'horizonDays' | 'minRepeatDays'>>): MealPlan =>
  updateSettings(plan, (settings) => ({ ...settings, ...changes }));

/** Adds a slot; it is not planned on any weekday until switched on. */
export const addSlot = (plan: MealPlan): MealPlan => {
  const slot: Slot = { id: nextId(plan, 'slot'), name: 'Neue Mahlzeit' };
  return updateSettings(plan, (settings) => ({ ...settings, slots: [...settings.slots, slot] }));
};

export const renameSlot = (plan: MealPlan, id: string, name: string): MealPlan =>
  updateSettings(plan, (settings) => ({
    ...settings,
    slots: settings.slots.map((slot) => (slot.id === id ? { ...slot, name } : slot)),
  }));

export const moveSlot = (plan: MealPlan, id: string, delta: number): MealPlan => {
  const moved = updateSettings(plan, (settings) => ({
    ...settings,
    slots: move(settings.slots, settings.slots.findIndex((s) => s.id === id), delta),
  }));
  return { ...moved, entries: sortEntries(moved, moved.entries) };
};

/** Removes a slot everywhere: from the week, from meals and every entry in it. */
export const removeSlot = (plan: MealPlan, id: string): MealPlan => ({
  meals: plan.meals.map((meal) => ({ ...meal, slotIds: meal.slotIds.filter((s) => s !== id) })),
  settings: {
    ...plan.settings,
    slots: plan.settings.slots.filter((slot) => slot.id !== id),
    week: plan.settings.week.map((rules) => rules.filter((rule) => rule.slotId !== id)),
  },
  entries: plan.entries.filter((entry) => entry.slotId !== id),
});

/** Plans a slot on a weekday with the given maximum effort, or not at all (null). */
export const setSlotRule = (plan: MealPlan, weekday: number, slotId: string, maxEffort: Effort | null): MealPlan =>
  updateSettings(plan, (settings) => {
    const slotOrder = new Map(settings.slots.map((s, i) => [s.id, i]));
    const week = settings.week.map((rules, day) => {
      if (day !== weekday) return rules;
      const others = rules.filter((rule) => rule.slotId !== slotId);
      const next = maxEffort === null ? others : [...others, { slotId, maxEffort }];
      return next.sort((a, b) => (slotOrder.get(a.slotId) ?? 0) - (slotOrder.get(b.slotId) ?? 0));
    });
    return { ...settings, week };
  });

// Entries

export const findEntry = (plan: MealPlan, date: IsoDate, slotId: string): PlanEntry | undefined =>
  plan.entries.find((e) => e.date === date && e.slotId === slotId);

export type EntryContent = { kind: 'meal'; mealId: string } | { kind: Exclude<EntryKind, 'meal'> };

const toEntry = (date: IsoDate, slotId: string, content: EntryContent, pinned: boolean): PlanEntry => ({
  date,
  slotId,
  kind: content.kind,
  mealId: content.kind === 'meal' ? content.mealId : null,
  pinned,
});

/** Puts something into a slot (or clears it with null). A choice made by hand is pinned. */
export const setEntry = (plan: MealPlan, date: IsoDate, slotId: string, content: EntryContent | null, pinned = true): MealPlan => {
  const others = plan.entries.filter((e) => !(e.date === date && e.slotId === slotId));
  const entries = content === null ? others : [...others, toEntry(date, slotId, content, pinned)];
  return { ...plan, entries: sortEntries(plan, entries) };
};

export const togglePinned = (plan: MealPlan, date: IsoDate, slotId: string): MealPlan => ({
  ...plan,
  entries: plan.entries.map((e) => (e.date === date && e.slotId === slotId ? { ...e, pinned: !e.pinned } : e)),
});

export interface SlotRef {
  date: IsoDate;
  slotId: string;
}

/** Exchanges the contents of two slots (one may be empty). Both are pinned afterwards: they were placed by hand. */
export const swapEntries = (plan: MealPlan, a: SlotRef, b: SlotRef): MealPlan => {
  if (a.date === b.date && a.slotId === b.slotId) return plan;
  const entryA = findEntry(plan, a.date, a.slotId);
  const entryB = findEntry(plan, b.date, b.slotId);
  const others = plan.entries.filter((e) => e !== entryA && e !== entryB);
  const moved: PlanEntry[] = [];
  if (entryA) moved.push({ ...entryA, ...b, pinned: true });
  if (entryB) moved.push({ ...entryB, ...a, pinned: true });
  return { ...plan, entries: sortEntries(plan, [...others, ...moved]) };
};

// Recipes of other households

/** The parts of a meal that an imported recipe determines. */
const recipeFields = (recipe: SharedRecipe) => ({
  name: recipe.name,
  effort: recipe.effort,
  tags: [...recipe.tags],
  ingredients: recipe.ingredients,
  recipe: recipe.recipe,
  photoId: recipe.photoId,
});

/** The meal that was imported from this recipe, if any. */
export const importedMeal = (plan: MealPlan, recipe: Pick<SharedRecipe, 'householdId' | 'recipeId'>): Meal | undefined =>
  plan.meals.find((m) => m.source?.householdId === recipe.householdId && m.source.recipeId === recipe.recipeId);

/**
 * Takes a recipe of another household into the repertoire. It stays linked:
 * new versions arrive by themselves and it cannot be changed here.
 * `copy` makes an independent meal of this household instead.
 */
export const importRecipe = (plan: MealPlan, recipe: SharedRecipe, copy = false): { plan: MealPlan; mealId: string } => {
  const existing = copy ? undefined : importedMeal(plan, recipe);
  if (existing) return { plan, mealId: existing.id };
  const meal: Meal = {
    ...createMeal(plan, recipe.name),
    ...recipeFields(recipe),
    source: copy ? null : { householdId: recipe.householdId, recipeId: recipe.recipeId, version: recipe.version },
  };
  return { plan: { ...plan, meals: [...plan.meals, meal] }, mealId: meal.id };
};

/** Turns an imported meal into this household's own, which can be changed and no longer follows the original. */
export const detachMeal = (plan: MealPlan, id: string): MealPlan => updateMeal(plan, id, { source: null });

/** Brings imported meals up to the newest published version; plan entries and planning settings stay. */
export const applyRecipeUpdates = (plan: MealPlan, recipes: SharedRecipe[]): MealPlan => {
  let changed = false;
  const meals = plan.meals.map((meal) => {
    if (!meal.source) return meal;
    const { householdId, recipeId, version } = meal.source;
    const recipe = recipes.find((r) => r.householdId === householdId && r.recipeId === recipeId);
    if (!recipe || recipe.version <= version) return meal;
    changed = true;
    return { ...meal, ...recipeFields(recipe), source: { householdId, recipeId, version: recipe.version } };
  });
  return changed ? { ...plan, meals } : plan;
};

/** True if the meal differs from what was published last time. */
export const changedSincePublished = (meal: Meal, recipe: SharedRecipe): boolean =>
  meal.name.trim() !== recipe.name
  || meal.effort !== recipe.effort
  || meal.tags.join('\n') !== recipe.tags.join('\n')
  || meal.ingredients !== recipe.ingredients
  || meal.recipe !== recipe.recipe
  || meal.photoId !== (meal.published?.photoId ?? null);
