/**
 * Core data model: everything the user enters. All other numbers are derived
 * from a FinancialPlan and are never stored (single source of truth).
 */

/**
 * `pillar3a` = gebundene Vorsorge (Säule 3a), `free` = frei verfügbar investiert (Säule 3b),
 * `cash` = Liquidität wie der Notgroschen (zählt nicht zum investierten Vermögen).
 */
export type AssetCategory = 'pillar3a' | 'free' | 'cash';

export interface Asset {
  id: string;
  name: string;
  category: AssetCategory;
  /** Current balance in CHF. */
  balance: number;
  /** Planned contribution in CHF per month. */
  monthlyContribution: number;
  /** Expected annual return as a fraction, e.g. 0.07 for 7 %. */
  expectedReturn: number;
  /** Optional current unit price (e.g. BTC price) to project its development. */
  unitPrice?: number;
}

/** Actual figures of a past year, keyed by asset id. */
export interface YearEndSnapshot {
  year: number;
  /** Balance at the end of the year. */
  balances: Record<string, number>;
  /** Net amount paid in during the year (negative = withdrawn). */
  contributions: Record<string, number>;
}

export interface Assumptions {
  currentYear: number;
  /** First year in retirement; the projection runs until the year before. */
  retirementYear: number;
  monthlyNetSalary: number;
  /** Number of salary payments per year (13 with a 13th month salary). */
  salaryPaymentsPerYear: number;
  /** Safe withdrawal rate in retirement, e.g. 0.04. */
  withdrawalRate: number;
  /** Expected annual inflation, e.g. 0.02. */
  inflation: number;
  /** AHV + Pensionskasse as share of the monthly net salary, e.g. 0.6. */
  statePensionReplacementRate: number;
  /** Required retirement income as share of the monthly net salary, e.g. 0.8. */
  targetReplacementRate: number;
}

export interface FinancialPlan {
  assumptions: Assumptions;
  assets: Asset[];
  history: YearEndSnapshot[];
}
