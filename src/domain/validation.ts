import { z } from 'zod';
import type { Budget } from './budget';

/**
 * Validation of user input. Every budget passes through here before it is
 * saved or evaluated, so derived figures always rest on consistent data.
 */

const MAX_AMOUNT = 100_000_000;

const id = z.string().trim().min(1).max(64);
const name = z.string().trim().min(1, 'Name fehlt').max(100);
const chf = z.number().finite('Zahl erwartet').nonnegative('Darf nicht negativ sein').max(MAX_AMOUNT);

const incomeSchema = z.object({ id, name, amount: chf });
const itemSchema = z.object({ id, name, amount: chf });
const categorySchema = z.object({ id, name, amount: chf, items: z.array(itemSchema) });

export const budgetSchema = z
  .object({
    incomes: z.array(incomeSchema),
    categories: z.array(categorySchema),
  })
  .superRefine((budget, ctx) => {
    const ids = new Set<string>();
    const unique = (value: string, path: (string | number)[]) => {
      if (ids.has(value)) ctx.addIssue({ code: 'custom', path, message: `Doppelte ID "${value}"` });
      ids.add(value);
    };
    budget.incomes.forEach((income, i) => unique(income.id, ['incomes', i, 'id']));
    budget.categories.forEach((category, c) => {
      unique(category.id, ['categories', c, 'id']);
      category.items.forEach((item, i) => unique(item.id, ['categories', c, 'items', i, 'id']));
    });
  }) satisfies z.ZodType<Budget>;

export interface ValidationIssue {
  path: string;
  message: string;
}

export type ValidationResult =
  | { ok: true; budget: Budget }
  | { ok: false; issues: ValidationIssue[] };

export const validateBudget = (input: unknown): ValidationResult => {
  const result = budgetSchema.safeParse(input);
  if (result.success) return { ok: true, budget: result.data };
  return {
    ok: false,
    issues: result.error.issues.map((i) => ({ path: i.path.join('.'), message: i.message })),
  };
};
