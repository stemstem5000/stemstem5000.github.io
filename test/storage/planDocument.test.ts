import { describe, expect, it } from 'vitest';
import { createEmptyPlan } from '../../src/domain';
import {
  InvalidDocumentError,
  appendRevision,
  createDocument,
  fileNameFor,
  isChangedElsewhere,
  latestRevision,
  nameFromFileName,
  parseDocument,
  restoreRevision,
  serializeDocument,
} from '../../src/storage/planDocument';
import { testPlan } from '../fixtures';

const T0 = new Date('2026-11-28T10:00:00.000Z');
const T1 = new Date('2026-11-28T11:00:00.000Z');
const T2 = new Date('2026-11-28T12:00:00.000Z');

const doc = () => createDocument('Anna', testPlan, 'Neu', T0);

describe('plan document', () => {
  it('round-trips through the file format', () => {
    const original = appendRevision(doc(), createEmptyPlan(2026), 'Zweite', T1);
    expect(parseDocument(serializeDocument(original), 'egal.json', T2)).toEqual(original);
  });

  it('imports a plain plan export of earlier versions as version 1', () => {
    const imported = parseDocument(JSON.stringify(testPlan), 'Anna Muster (1).json', T0);
    expect(imported.name).toBe('Anna Muster');
    expect(imported.revisions).toEqual([{ version: 1, savedAt: T0.toISOString(), note: 'Importiert aus älterem Export', plan: testPlan }]);
  });

  it('rejects files that are not JSON, invalid plans and broken histories', () => {
    expect(() => parseDocument('{nope', 'x.json', T0)).toThrow(InvalidDocumentError);
    expect(() => parseDocument(JSON.stringify({ assets: 'x' }), 'x.json', T0)).toThrow(InvalidDocumentError);

    const gap = { ...doc(), revisions: [{ ...latestRevision(doc()), version: 2 }] };
    expect(() => parseDocument(JSON.stringify(gap), 'x.json', T0)).toThrow(/Version 1 erwartet/);

    const unknownFormat = { ...doc(), formatVersion: 99 };
    expect(() => parseDocument(JSON.stringify(unknownFormat), 'x.json', T0)).toThrow(InvalidDocumentError);

    const badPlan = { ...doc(), revisions: [{ ...latestRevision(doc()), plan: { ...testPlan, assets: [{ id: 'a' }] } }] };
    expect(() => parseDocument(JSON.stringify(badPlan), 'x.json', T0)).toThrow(InvalidDocumentError);
  });

  it('appends validated revisions only', () => {
    const next = appendRevision(doc(), createEmptyPlan(2026), ' Update ', T1);
    expect(latestRevision(next)).toMatchObject({ version: 2, note: 'Update', savedAt: T1.toISOString() });
    const invalid = { ...testPlan, assumptions: { ...testPlan.assumptions, retirementYear: 2000 } };
    expect(() => appendRevision(doc(), invalid, '', T1)).toThrow(InvalidDocumentError);
  });

  it('restores an old version as a new one without losing history', () => {
    const changed = appendRevision(doc(), createEmptyPlan(2026), '', T1);
    const restored = restoreRevision(changed, 1, T2);
    expect(restored.revisions.map((r) => r.version)).toEqual([1, 2, 3]);
    expect(latestRevision(restored).plan).toEqual(testPlan);
    expect(() => restoreRevision(changed, 9, T2)).toThrow();
  });

  it('detects a file that was changed elsewhere', () => {
    const known = doc();
    expect(isChangedElsewhere(known, known)).toBe(false);
    expect(isChangedElsewhere(known, appendRevision(known, testPlan, '', T1))).toBe(true);
    expect(isChangedElsewhere(known, createDocument('Anna', testPlan, 'Neu', T1))).toBe(true);
  });

  it('derives safe file names', () => {
    expect(fileNameFor(createDocument('A/B: C', testPlan, '', T0))).toBe('A-B- C.json');
    expect(nameFromFileName('Plan (3).JSON')).toBe('Plan');
    expect(nameFromFileName('.json')).toBe('Unbenannt');
  });
});
