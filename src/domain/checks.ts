import type { BudgetSummary } from './summary';
import { formatAmount } from './formatAmount';
import { roundCents, sum } from './math';

/** Plausibility and consistency checks, re-run after every change. */

export interface CheckResult {
  id: string;
  label: string;
  passed: boolean;
  detail: string;
}

export const runChecks = (summary: BudgetSummary): CheckResult[] => {
  const { income, expenses, unassigned, categories } = summary;
  const empty = categories.filter((c) => c.total <= 0);
  const reconciled = roundCents(sum(categories.map((c) => c.total)) + unassigned) === income;

  return [
    {
      id: 'income',
      label: 'Einkommen erfasst',
      passed: income > 0,
      detail: income > 0 ? `${formatAmount(income)} pro Monat` : 'Noch kein Einkommen eingetragen',
    },
    {
      id: 'within-budget',
      label: 'Ausgaben im Rahmen',
      passed: expenses <= income,
      detail: expenses <= income
        ? `${formatAmount(unassigned)} noch nicht verteilt`
        : `${formatAmount(-unassigned)} mehr ausgegeben als eingenommen`,
    },
    {
      id: 'categories-filled',
      label: 'Alle Kategorien mit Betrag',
      passed: empty.length === 0,
      detail: empty.length === 0 ? `${categories.length} Kategorien` : `Ohne Betrag: ${empty.map((c) => c.name).join(', ')}`,
    },
    {
      id: 'reconciled',
      label: 'Summen stimmen',
      passed: reconciled,
      detail: 'Kategorien + nicht verteilt = Einkommen',
    },
  ];
};
