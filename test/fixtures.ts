import { createDefaultSettings, type Meal, type MealPlan } from '../src/domain';

/** Fixed, fictional repertoire for deterministic tests. Default settings: slot-1 = Mittag, slot-2 = Abend. */
const meal = (id: string, name: string, overrides: Partial<Meal> = {}): Meal => ({
  id,
  name,
  frequency: 'often',
  effort: 'normal',
  tags: [],
  slotIds: [],
  active: true,
  lastCooked: null,
  ingredients: '',
  recipe: '',
  photoId: null,
  source: null,
  published: null,
  note: '',
  ...overrides,
});

export const testPlan: MealPlan = {
  meals: [
    meal('meal-1', 'Pasta', { tags: ['Pasta'] }),
    meal('meal-2', 'Curry', { effort: 'quick', tags: ['vegetarisch'] }),
    meal('meal-3', 'Risotto', { frequency: 'regular' }),
    meal('meal-4', 'Lasagne', { frequency: 'occasional', effort: 'elaborate', tags: ['Pasta'] }),
    meal('meal-5', 'Fondue', { frequency: 'rare', effort: 'elaborate', lastCooked: '2026-11-20' }),
    meal('meal-6', 'Omelette', { effort: 'quick' }),
    meal('meal-7', 'Tacos', { frequency: 'regular', effort: 'quick' }),
    meal('meal-8', 'Salat', { effort: 'quick', slotIds: ['slot-1'] }),
  ],
  settings: createDefaultSettings(),
  entries: [],
};

/** A Monday. */
export const MONDAY = '2026-12-14';

/** The test repertoire plus enough quick everyday meals to fill every slot. */
export const largePlan: MealPlan = {
  ...testPlan,
  meals: [
    ...testPlan.meals,
    ...Array.from({ length: 10 }, (_, i) => meal(`meal-${i + 9}`, `Alltag ${i + 1}`, { effort: 'quick' })),
  ],
};
