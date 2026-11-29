import { z } from 'zod';
import type { FinancialPlan } from './plan';

/**
 * Validation of user input. Every plan passes through here before it is
 * persisted or calculated, so derived figures always rest on consistent data.
 */

const MIN_YEAR = 1900;
const MAX_YEAR = 2200;
const MAX_PROJECTION_YEARS = 100;

const chf = z.number().finite().nonnegative();
const rate = z.number().finite().min(-1).max(10);
const share = z.number().finite().min(0).max(10);
const year = z.number().int().min(MIN_YEAR).max(MAX_YEAR);

const assetSchema = z.object({
  id: z.string().trim().min(1).max(64),
  name: z.string().trim().min(1).max(100),
  category: z.enum(['pillar3a', 'free']),
  balance: chf,
  monthlyContribution: chf,
  expectedReturn: rate,
  unitPrice: z.number().finite().positive().optional(),
});

const MAX_AMOUNT = 1e12;

const snapshotSchema = z.object({
  year,
  balances: z.record(z.string(), chf),
  // Optional in files written before contributions existed.
  contributions: z.record(z.string(), z.number().finite().min(-MAX_AMOUNT).max(MAX_AMOUNT)).default({}),
});

const assumptionsSchema = z.object({
  currentYear: year,
  retirementYear: year,
  emergencyFund: chf,
  monthlyNetSalary: chf,
  salaryPaymentsPerYear: z.number().int().min(12).max(14),
  withdrawalRate: z.number().finite().min(0).max(1),
  inflation: rate,
  statePensionReplacementRate: share,
  targetReplacementRate: share,
});

export const financialPlanSchema = z
  .object({
    assumptions: assumptionsSchema,
    assets: z.array(assetSchema),
    history: z.array(snapshotSchema),
  })
  .superRefine((plan, ctx) => {
    const { currentYear, retirementYear } = plan.assumptions;
    const issue = (path: (string | number)[], message: string) =>
      ctx.addIssue({ code: 'custom', path, message });

    if (retirementYear <= currentYear) {
      issue(['assumptions', 'retirementYear'], 'Pensionierungsjahr muss nach dem aktuellen Jahr liegen');
    }
    if (retirementYear - currentYear > MAX_PROJECTION_YEARS) {
      issue(['assumptions', 'retirementYear'], `Projektion maximal ${MAX_PROJECTION_YEARS} Jahre`);
    }

    const assetIds = new Set<string>();
    plan.assets.forEach((asset, index) => {
      if (assetIds.has(asset.id)) issue(['assets', index, 'id'], `Doppelte Anlage-ID "${asset.id}"`);
      assetIds.add(asset.id);
    });

    const snapshotYears = new Set<number>();
    plan.history.forEach((snapshot, index) => {
      if (snapshot.year >= currentYear) {
        issue(['history', index, 'year'], 'Historische Werte müssen vor dem aktuellen Jahr liegen');
      }
      if (snapshotYears.has(snapshot.year)) {
        issue(['history', index, 'year'], `Jahr ${snapshot.year} ist doppelt erfasst`);
      }
      snapshotYears.add(snapshot.year);
      for (const field of ['balances', 'contributions'] as const) {
        for (const assetId of Object.keys(snapshot[field])) {
          if (!assetIds.has(assetId)) issue(['history', index, field, assetId], `Unbekannte Anlage "${assetId}"`);
        }
      }
    });
  }) satisfies z.ZodType<FinancialPlan>;

export interface ValidationIssue {
  path: string;
  message: string;
}

export type ValidationResult =
  | { ok: true; plan: FinancialPlan }
  | { ok: false; issues: ValidationIssue[] };

export const validatePlan = (input: unknown): ValidationResult => {
  const result = financialPlanSchema.safeParse(input);
  if (result.success) return { ok: true, plan: result.data };
  return {
    ok: false,
    issues: result.error.issues.map((i) => ({ path: i.path.join('.'), message: i.message })),
  };
};
