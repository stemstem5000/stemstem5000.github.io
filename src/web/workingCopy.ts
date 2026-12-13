import { validateMealPlan, type MealPlan } from '../domain';
import { latestRevision, parseDocument, serializeDocument, type PlanDocument } from '../storage/planDocument';

/**
 * Safety net in the browser's local storage: the open document and the
 * unsaved draft survive a reload or a closed tab, even before the file is saved.
 * The data stays on this device.
 */
const STORAGE_KEY = 'meal-plan-app:working-copy';

export interface WorkingCopy {
  document: PlanDocument;
  draft: MealPlan;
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
  // Without photos: they are kept in the browser's photo store (web/photos), local storage is small.
  const stored: StoredWorkingCopy = { ...copy, document: serializeDocument(copy.document, {}) };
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
    const draft = validateMealPlan(stored.draft);
    return {
      document,
      // An invalid draft (e.g. an empty name while typing) is still worth keeping.
      draft: draft.ok ? draft.plan : isPlanShaped(stored.draft) ? stored.draft : latestRevision(document).plan,
      fileName: stored.fileName,
      savedToFile: stored.savedToFile === true,
    };
  } catch {
    return undefined;
  }
};

const isPlanShaped = (value: unknown): value is MealPlan =>
  typeof value === 'object' && value !== null
  && Array.isArray((value as MealPlan).meals) && Array.isArray((value as MealPlan).entries)
  && typeof (value as MealPlan).settings === 'object' && (value as MealPlan).settings !== null
  && Array.isArray((value as MealPlan).settings.slots) && Array.isArray((value as MealPlan).settings.week);

export const clearWorkingCopy = (): void => localStorage.removeItem(STORAGE_KEY);
