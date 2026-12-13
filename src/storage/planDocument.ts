import { z } from 'zod';
import { mealPlanSchema, validateMealPlan, type MealPlan, type ValidationIssue } from '../domain';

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
  })
  .superRefine((doc, ctx) => {
    doc.revisions.forEach((revision, index) => {
      if (revision.version !== index + 1) {
        ctx.addIssue({ code: 'custom', path: ['revisions', index, 'version'], message: `Version ${index + 1} erwartet` });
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

export const serializeDocument = (doc: PlanDocument): string => `${JSON.stringify(doc, null, 2)}\n`;

export const latestRevision = (doc: PlanDocument): Revision => doc.revisions[doc.revisions.length - 1]!;

/** Appends a validated plan as the next version. */
export const appendRevision = (doc: PlanDocument, plan: MealPlan, note: string, now: Date): PlanDocument => {
  const result = validateMealPlan(plan);
  if (!result.ok) throw new InvalidDocumentError(result.issues);
  const revision: Revision = {
    version: latestRevision(doc).version + 1,
    savedAt: now.toISOString(),
    note: note.trim(),
    plan: result.plan,
  };
  return { ...doc, revisions: [...doc.revisions, revision] };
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
