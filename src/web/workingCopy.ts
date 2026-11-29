import { validatePlan, type FinancialPlan } from '../domain';
import { migratePlan } from '../storage/migrations';
import { parseDocument, serializeDocument, type PlanDocument } from '../storage/planDocument';

/**
 * Safety net in the browser's local storage: the open document and the
 * unsaved draft survive a reload or a closed tab, even before the file is saved.
 * The data stays on this device.
 */
const STORAGE_KEY = 'finanzapp:working-copy';

export interface WorkingCopy {
  document: PlanDocument;
  draft: FinancialPlan;
  fileName: string;
  /** False if the document holds versions that were not written to a file yet. */
  savedToFile: boolean;
}

interface StoredWorkingCopy {
  document: string;
  draft: unknown;
  fileName: string;
  savedToFile: boolean;
}

export const storeWorkingCopy = (copy: WorkingCopy): void => {
  const stored: StoredWorkingCopy = { ...copy, document: serializeDocument(copy.document) };
  try {
    localStorage.setItem(STORAGE_KEY, JSON.stringify(stored));
  } catch {
    // Storage full or disabled: the file remains the source of truth.
  }
};

/** Loads the working copy; anything inconsistent is ignored rather than trusted. */
export const loadWorkingCopy = (): WorkingCopy | undefined => {
  try {
    const raw = localStorage.getItem(STORAGE_KEY);
    if (raw === null) return undefined;
    const stored = JSON.parse(raw) as StoredWorkingCopy;
    const document = parseDocument(stored.document, stored.fileName, new Date());
    const draft = validatePlan(migratePlan(stored.draft));
    return {
      document,
      draft: draft.ok ? draft.plan : document.revisions[document.revisions.length - 1]!.plan,
      fileName: stored.fileName,
      savedToFile: stored.savedToFile === true,
    };
  } catch {
    return undefined;
  }
};

export const clearWorkingCopy = (): void => localStorage.removeItem(STORAGE_KEY);
