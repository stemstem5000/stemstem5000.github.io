import { describe, expect, it } from 'vitest';
import {
  InvalidDocumentError,
  appendRevision,
  createDocument,
  isChangedElsewhere,
  latestRevision,
  MAX_REVISIONS,
  parseDocument,
  restoreRevision,
  serializeDocument,
} from '../../src/storage/planDocument';
import { addMeal } from '../../src/domain';
import { testPlan } from '../fixtures';

const t0 = new Date('2026-11-28T10:00:00Z');
const t1 = new Date('2026-11-28T11:00:00Z');

describe('plan document', () => {
  it('round-trips through JSON', () => {
    const doc = createDocument('Test', testPlan, 'Neu', t0);
    expect(parseDocument(serializeDocument(doc))).toEqual(doc);
  });

  it('appends and restores versions without losing history', () => {
    const doc = createDocument('Test', testPlan, 'Neu', t0);
    const changed = appendRevision(doc, addMeal(testPlan, 'Suppe'), 'Suppe', t1);
    const restored = restoreRevision(changed, 1, t1);
    expect(restored.revisions.map((r) => r.version)).toEqual([1, 2, 3]);
    expect(latestRevision(restored).plan).toEqual(testPlan);
  });

  it('keeps only the newest versions', () => {
    let doc = createDocument('Test', testPlan, 'Neu', t0);
    for (let i = 0; i < MAX_REVISIONS + 5; i++) doc = appendRevision(doc, testPlan, `Stand ${i}`, t1);
    expect(doc.revisions).toHaveLength(MAX_REVISIONS);
    expect(doc.revisions[0]!.version).toBe(7);
    expect(latestRevision(doc).version).toBe(MAX_REVISIONS + 6);
    expect(parseDocument(serializeDocument(doc))).toEqual(doc);
  });

  it('rejects broken files', () => {
    expect(() => parseDocument('{')).toThrow(InvalidDocumentError);
    const doc = createDocument('Test', testPlan, 'Neu', t0);
    const broken = { ...doc, revisions: [doc.revisions[0], { ...doc.revisions[0], version: 1 }] };
    expect(() => parseDocument(JSON.stringify(broken))).toThrow(InvalidDocumentError);
  });

  it('detects changes made elsewhere', () => {
    const doc = createDocument('Test', testPlan, 'Neu', t0);
    const elsewhere = appendRevision(doc, testPlan, '', t1);
    expect(isChangedElsewhere(doc, doc)).toBe(false);
    expect(isChangedElsewhere(doc, elsewhere)).toBe(true);
  });
});
