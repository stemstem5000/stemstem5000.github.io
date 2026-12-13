import { z } from 'zod';
import { mealPlanSchema, PHOTO_ID, validateMealPlan, type MealPlan, type ValidationIssue } from '../domain';
import { PHOTO_DATA_URL } from './photos';

/**
 * The file format: one JSON file per meal plan containing the full revision
 * history. The file is the single source of truth; the website itself
 * stores nothing on a server.
 */

export const FILE_FORMAT = 'meal-plan-app';
export const FORMAT_VERSION = 1;

export interface Revision {
  version: number;
  savedAt: string;
  note: string;
  plan: MealPlan;
}

export interface PlanDocument {
  format: typeof FILE_FORMAT;
  formatVersion: typeof FORMAT_VERSION;
  name: string;
  /** Oldest first; versions are 1, 2, 3, … without gaps. */
  revisions: Revision[];
  /**
   * Photos of the meals by id, as data URLs. Only in the file: while the
   * document is open they are kept in the browser (see web/photos), and
   * written back when the file is saved.
   */
  photos?: Record<string, string>;
}

const revisionSchema = z.object({
  version: z.number().int().positive(),
  savedAt: z.iso.datetime(),
  note: z.string().max(200),
  plan: mealPlanSchema,
});

const documentSchema = z
  .object({
    format: z.literal(FILE_FORMAT),
    formatVersion: z.literal(FORMAT_VERSION),
    name: z.string().trim().min(1).max(100),
    revisions: z.array(revisionSchema).min(1),
    photos: z.record(z.string().regex(PHOTO_ID), z.string().regex(PHOTO_DATA_URL, 'Kein gültiges Foto')).optional(),
  })
  .superRefine((doc, ctx) => {
    // Old versions are dropped (see MAX_REVISIONS), so the numbers need not start at 1, but they keep growing.
    doc.revisions.forEach((revision, index) => {
      const previous = doc.revisions[index - 1];
      if (previous && revision.version <= previous.version) {
        ctx.addIssue({ code: 'custom', path: ['revisions', index, 'version'], message: `Muss grösser als ${previous.version} sein` });
      }
    });
  });

export class InvalidDocumentError extends Error {
  constructor(readonly issues: ValidationIssue[]) {
    super(`Ungültige Datei: ${issues.map((i) => `${i.path || '(Datei)'}: ${i.message}`).join('; ')}`);
    this.name = 'InvalidDocumentError';
  }
}

const toIssues = (error: z.ZodError): ValidationIssue[] =>
  error.issues.map((i) => ({ path: i.path.join('.'), message: i.message }));

export const createDocument = (name: string, plan: MealPlan, note: string, now: Date): PlanDocument => ({
  format: FILE_FORMAT,
  formatVersion: FORMAT_VERSION,
  name: name.trim(),
  revisions: [{ version: 1, savedAt: now.toISOString(), note, plan }],
});

/** Reads file content into a document. Everything is validated; inconsistent files are rejected as a whole. */
export const parseDocument = (content: string): PlanDocument => {
  let raw: unknown;
  try {
    raw = JSON.parse(content);
  } catch {
    throw new InvalidDocumentError([{ path: '', message: 'Keine gültige JSON-Datei' }]);
  }
  const result = documentSchema.safeParse(raw);
  if (!result.success) throw new InvalidDocumentError(toIssues(result.error));
  return result.data as PlanDocument;
};

/** Writes the document; `photos` replaces the photos it carries, e.g. by those kept in the browser. */
export const serializeDocument = (doc: PlanDocument, photos?: Record<string, string>): string => {
  const { photos: own, ...rest } = doc;
  const all = photos ?? own;
  return `${JSON.stringify(all && Object.keys(all).length > 0 ? { ...rest, photos: all } : rest, null, 2)}\n`;
};

/** Every photo a version of the document or the draft refers to: these are written into the file. */
export const referencedPhotoIds = (doc: PlanDocument, ...plans: MealPlan[]): string[] => {
  const ids = new Set<string>();
  for (const plan of [...doc.revisions.map((r) => r.plan), ...plans]) {
    for (const meal of plan.meals) if (meal.photoId) ids.add(meal.photoId);
  }
  return [...ids];
};

export const latestRevision = (doc: PlanDocument): Revision => doc.revisions[doc.revisions.length - 1]!;

/** How many versions a file keeps; older ones are dropped when a new one is saved. */
export const MAX_REVISIONS = 30;

/** Appends a validated plan as the next version and drops the oldest beyond MAX_REVISIONS. */
export const appendRevision = (doc: PlanDocument, plan: MealPlan, note: string, now: Date): PlanDocument => {
  const result = validateMealPlan(plan);
  if (!result.ok) throw new InvalidDocumentError(result.issues);
  const revision: Revision = {
    version: latestRevision(doc).version + 1,
    savedAt: now.toISOString(),
    note: note.trim(),
    plan: result.plan,
  };
  return { ...doc, revisions: [...doc.revisions, revision].slice(-MAX_REVISIONS) };
};

/** Restores an older version by appending it as the newest one; nothing is lost. */
export const restoreRevision = (doc: PlanDocument, version: number, now: Date): PlanDocument => {
  const revision = doc.revisions.find((r) => r.version === version);
  if (revision === undefined) throw new Error(`Version ${version} existiert nicht`);
  return appendRevision(doc, revision.plan, `Wiederhergestellt aus Version ${version}`, now);
};

export const fileNameFor = (doc: PlanDocument): string => `${doc.name.replace(/[\\/:*?"<>|]/g, '-')}.json`;

/**
 * True if the file on disk is no longer the state that was last read or
 * written, i.e. it was changed elsewhere (e.g. on another device via a synced folder).
 */
export const isChangedElsewhere = (lastKnown: PlanDocument, onDisk: PlanDocument): boolean => {
  const known = latestRevision(lastKnown);
  const disk = latestRevision(onDisk);
  return known.version !== disk.version || known.savedAt !== disk.savedAt;
};
