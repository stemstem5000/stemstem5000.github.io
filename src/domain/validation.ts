import { z } from 'zod';
import { isIsoDate } from './dates';
import type { MealPlan } from './mealPlan';
import { MAX_INGREDIENTS_LENGTH, splitRecipe } from './recipeText';

/**
 * Validation of user input. Every plan passes through here before it is
 * saved, so suggestions and history always rest on consistent data.
 */

export const MAX_HORIZON_DAYS = 60;
export const MAX_REPEAT_DAYS = 60;
export const MAX_RECIPE_LENGTH = 20_000;
export const PHOTO_ID = /^[a-f0-9]{16}$/;
/** Ids of households and published recipes. */
export const PUBLIC_ID = /^[a-f0-9]{16}$/;

const id = z.string().trim().min(1).max(64);
const name = z.string().trim().min(1, 'Name fehlt').max(100, 'Höchstens 100 Zeichen');
const isoDate = z.string().refine(isIsoDate, 'Datum ungültig');
const effort = z.enum(['quick', 'normal', 'elaborate']);

const mealFields = z.object({
  id,
  name,
  frequency: z.enum(['often', 'regular', 'occasional', 'rare']),
  effort,
  tags: z.array(z.string().trim().min(1).max(30)).max(20),
  slotIds: z.array(id),
  active: z.boolean(),
  lastCooked: isoDate.nullable(),
  note: z.string().max(500, 'Höchstens 500 Zeichen'),
  // Added later: plans saved before have neither.
  ingredients: z.string().max(MAX_INGREDIENTS_LENGTH, `Höchstens ${MAX_INGREDIENTS_LENGTH} Zeichen`).default(''),
  recipe: z.string().max(MAX_RECIPE_LENGTH, `Höchstens ${MAX_RECIPE_LENGTH} Zeichen`).default(''),
  photoId: z.string().regex(PHOTO_ID, 'Foto-ID ungültig').nullable().default(null),
  source: z.object({
    householdId: z.string().regex(PUBLIC_ID),
    recipeId: z.string().regex(PUBLIC_ID),
    version: z.number().int().min(1),
  }).nullable().default(null),
  published: z.object({
    recipeId: z.string().regex(PUBLIC_ID),
    photoId: z.string().regex(PHOTO_ID).nullable(),
  }).nullable().default(null),
});

/** Meals saved before ingredients had their own field: split the recipe at its headings. */
const mealSchema = z.preprocess((raw) => {
  if (raw && typeof raw === 'object' && !('ingredients' in raw) && typeof (raw as { recipe?: unknown }).recipe === 'string') {
    return { ...raw, ...splitRecipe((raw as { recipe: string }).recipe) };
  }
  return raw;
}, mealFields);

const slotSchema = z.object({ id, name });
const slotRuleSchema = z.object({ slotId: id, maxEffort: effort });

const settingsSchema = z.object({
  slots: z.array(slotSchema).min(1, 'Mindestens eine Mahlzeit pro Tag'),
  week: z.array(z.array(slotRuleSchema)).length(7),
  horizonDays: z.number().int('Ganze Zahl erwartet').min(1, 'Mindestens 1 Tag').max(MAX_HORIZON_DAYS, `Höchstens ${MAX_HORIZON_DAYS} Tage`),
  minRepeatDays: z.number().int('Ganze Zahl erwartet').min(0, 'Darf nicht negativ sein').max(MAX_REPEAT_DAYS, `Höchstens ${MAX_REPEAT_DAYS} Tage`),
});

const entrySchema = z.object({
  date: isoDate,
  slotId: id,
  kind: z.enum(['meal', 'out', 'leftovers']),
  mealId: id.nullable(),
  pinned: z.boolean(),
});

export const mealPlanSchema = z
  .object({
    meals: z.array(mealSchema),
    settings: settingsSchema,
    entries: z.array(entrySchema),
  })
  .superRefine((plan, ctx) => {
    const ids = new Set<string>();
    const unique = (value: string, path: (string | number)[]) => {
      if (ids.has(value)) ctx.addIssue({ code: 'custom', path, message: `Doppelte ID "${value}"` });
      ids.add(value);
    };
    plan.meals.forEach((meal, i) => unique(meal.id, ['meals', i, 'id']));
    plan.settings.slots.forEach((slot, i) => unique(slot.id, ['settings', 'slots', i, 'id']));

    const slotIds = new Set(plan.settings.slots.map((s) => s.id));
    const mealIds = new Set(plan.meals.map((m) => m.id));

    plan.meals.forEach((meal, i) => meal.slotIds.forEach((slotId, s) => {
      if (!slotIds.has(slotId)) ctx.addIssue({ code: 'custom', path: ['meals', i, 'slotIds', s], message: 'Unbekannte Mahlzeit' });
    }));

    plan.settings.week.forEach((rules, day) => {
      const seen = new Set<string>();
      rules.forEach((rule, r) => {
        if (!slotIds.has(rule.slotId)) ctx.addIssue({ code: 'custom', path: ['settings', 'week', day, r, 'slotId'], message: 'Unbekannte Mahlzeit' });
        if (seen.has(rule.slotId)) ctx.addIssue({ code: 'custom', path: ['settings', 'week', day, r, 'slotId'], message: 'Doppelt' });
        seen.add(rule.slotId);
      });
    });

    const keys = new Set<string>();
    plan.entries.forEach((entry, i) => {
      const path = ['entries', i];
      if (!slotIds.has(entry.slotId)) ctx.addIssue({ code: 'custom', path: [...path, 'slotId'], message: 'Unbekannte Mahlzeit' });
      if (entry.kind === 'meal' && (entry.mealId === null || !mealIds.has(entry.mealId))) {
        ctx.addIssue({ code: 'custom', path: [...path, 'mealId'], message: 'Unbekanntes Gericht' });
      }
      if (entry.kind !== 'meal' && entry.mealId !== null) {
        ctx.addIssue({ code: 'custom', path: [...path, 'mealId'], message: 'Nur bei einem Gericht erlaubt' });
      }
      const key = `${entry.date}|${entry.slotId}`;
      if (keys.has(key)) ctx.addIssue({ code: 'custom', path, message: `Doppelter Eintrag am ${entry.date}` });
      keys.add(key);
    });
  }) satisfies z.ZodType<MealPlan>;

export interface ValidationIssue {
  path: string;
  message: string;
}

export type ValidationResult =
  | { ok: true; plan: MealPlan }
  | { ok: false; issues: ValidationIssue[] };

export const validateMealPlan = (input: unknown): ValidationResult => {
  const result = mealPlanSchema.safeParse(input);
  if (result.success) return { ok: true, plan: result.data };
  return {
    ok: false,
    issues: result.error.issues.map((i) => ({ path: i.path.join('.'), message: i.message })),
  };
};
