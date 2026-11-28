import { validatePlan, type FinancialPlan, type ValidationIssue } from '../domain';
import type { RevisionInfo, RevisionStore } from './revisionStore';

/**
 * Consistency layer between API and storage: only validated plans are stored,
 * concurrent edits are detected via optimistic locking, and stored data is
 * re-validated on read so a corrupted database never reaches the calculation.
 */
export interface PlanRevision {
  version: number;
  savedAt: string;
  note: string;
  plan: FinancialPlan;
}

export class PlanValidationError extends Error {
  constructor(readonly issues: ValidationIssue[]) {
    super(`Invalid plan: ${issues.map((i) => `${i.path}: ${i.message}`).join('; ')}`);
    this.name = 'PlanValidationError';
  }
}

export class RevisionNotFoundError extends Error {
  constructor(readonly version: number) {
    super(`Revision ${version} not found`);
    this.name = 'RevisionNotFoundError';
  }
}

export const parsePlan = (data: unknown): FinancialPlan => {
  const result = validatePlan(data);
  if (!result.ok) throw new PlanValidationError(result.issues);
  return result.plan;
};

export class PlanService {
  constructor(private readonly store: RevisionStore) {}

  current(): PlanRevision {
    const revision = this.store.latest();
    if (revision === undefined) throw new RevisionNotFoundError(0);
    return { ...revision, plan: parsePlan(revision.data) };
  }

  history(): RevisionInfo[] {
    return this.store.list();
  }

  save(input: unknown, expectedVersion: number, note = ''): PlanRevision {
    const plan = parsePlan(input);
    const revision = this.store.append(expectedVersion, plan, note.trim());
    return { ...revision, plan };
  }

  /** Restores an older revision by appending it as a new version. */
  restore(version: number, expectedVersion: number): PlanRevision {
    const revision = this.store.get(version);
    if (revision === undefined) throw new RevisionNotFoundError(version);
    return this.save(revision.data, expectedVersion, `Wiederhergestellt aus Version ${version}`);
  }
}
