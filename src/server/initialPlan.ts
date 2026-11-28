import { existsSync, readFileSync } from 'node:fs';
import { validatePlan, type FinancialPlan } from '../domain';
import { examplePlan } from './examplePlan';

export interface InitialPlan {
  plan: FinancialPlan;
  source: string;
}

/**
 * Plan used to fill an empty database: a personal seed file (kept out of git)
 * if present, otherwise the fictional example plan.
 */
export const loadInitialPlan = (seedPath: string): InitialPlan => {
  if (!existsSync(seedPath)) return { plan: examplePlan, source: 'Beispielplan' };

  const result = validatePlan(JSON.parse(readFileSync(seedPath, 'utf8')));
  if (!result.ok) {
    const details = result.issues.map((i) => `  ${i.path}: ${i.message}`).join('\n');
    throw new Error(`Seed-Datei ${seedPath} ist ungültig:\n${details}`);
  }
  return { plan: result.plan, source: 'Import aus Seed-Datei' };
};
