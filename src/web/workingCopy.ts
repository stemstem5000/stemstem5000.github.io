import { validateBudget, type Budget } from '../domain';
import { latestRevision, parseDocument, serializeDocument, type BudgetDocument } from '../storage/budgetDocument';

/**
 * Safety net in the browser's local storage: the open document and the
 * unsaved draft survive a reload or a closed tab, even before the file is saved.
 * The data stays on this device.
 */
const STORAGE_KEY = 'budget-app:working-copy';

export interface WorkingCopy {
  document: BudgetDocument;
  draft: Budget;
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
    const document = parseDocument(stored.document);
    const draft = validateBudget(stored.draft);
    return {
      document,
      // An invalid draft (e.g. an empty name while typing) is still worth keeping.
      draft: draft.ok ? draft.budget : isBudgetShaped(stored.draft) ? stored.draft : latestRevision(document).budget,
      fileName: stored.fileName,
      savedToFile: stored.savedToFile === true,
    };
  } catch {
    return undefined;
  }
};

const isBudgetShaped = (value: unknown): value is Budget =>
  typeof value === 'object' && value !== null
  && Array.isArray((value as Budget).incomes) && Array.isArray((value as Budget).categories);

export const clearWorkingCopy = (): void => localStorage.removeItem(STORAGE_KEY);
