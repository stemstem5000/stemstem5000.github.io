import { z } from 'zod';
import { financialPlanSchema, validatePlan, type FinancialPlan, type ValidationIssue } from '../domain';
import { migrateDocument, migratePlan } from './migrations';

/**
 * The file format: one JSON file per client (Mandant) containing the full
 * revision history. The file is the single source of truth; the website
 * itself stores nothing on a server.
 */

export const FILE_FORMAT = 'finanzapp-plan';
export const FORMAT_VERSION = 2;

export interface Revision {
  version: number;
  savedAt: string;
  note: string;
  plan: FinancialPlan;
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
  plan: financialPlanSchema,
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

const firstRevision = (plan: FinancialPlan, note: string, now: Date): Revision => ({
  version: 1,
  savedAt: now.toISOString(),
  note,
  plan,
});

export const createDocument = (name: string, plan: FinancialPlan, note: string, now: Date): PlanDocument => ({
  format: FILE_FORMAT,
  formatVersion: FORMAT_VERSION,
  name: name.trim(),
  revisions: [firstRevision(plan, note, now)],
});

/**
 * Reads file content into a document. Accepts the current format and plain
 * plan exports of earlier app versions (which become version 1).
 * Everything is validated; inconsistent files are rejected as a whole.
 */
export const parseDocument = (content: string, fileName: string, now: Date): PlanDocument => {
  let raw: unknown;
  try {
    raw = JSON.parse(content);
  } catch {
    throw new InvalidDocumentError([{ path: '', message: 'Keine gültige JSON-Datei' }]);
  }

  const isDocument = typeof raw === 'object' && raw !== null && 'format' in raw;
  if (!isDocument) {
    const legacy = validatePlan(migratePlan(raw));
    if (!legacy.ok) throw new InvalidDocumentError(legacy.issues);
    return createDocument(nameFromFileName(fileName), legacy.plan, 'Importiert aus älterem Export', now);
  }

  const result = documentSchema.safeParse(migrateDocument(raw as Record<string, unknown>));
  if (!result.success) throw new InvalidDocumentError(toIssues(result.error));
  return result.data as PlanDocument;
};

export const serializeDocument = (doc: PlanDocument): string => `${JSON.stringify(doc, null, 2)}\n`;

export const latestRevision = (doc: PlanDocument): Revision => doc.revisions[doc.revisions.length - 1]!;

/** Appends a validated plan as the next version. */
export const appendRevision = (doc: PlanDocument, plan: FinancialPlan, note: string, now: Date): PlanDocument => {
  const result = validatePlan(plan);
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

export const renameDocument = (doc: PlanDocument, name: string): PlanDocument => ({ ...doc, name: name.trim() });

export const nameFromFileName = (fileName: string): string =>
  fileName.replace(/\.json$/i, '').replace(/\s*\(\d+\)$/, '').trim() || 'Unbenannt';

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
