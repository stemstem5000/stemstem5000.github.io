import { describe, expect, it } from 'vitest';
import {
  InvalidDocumentError,
  appendRevision,
  createDocument,
  isChangedElsewhere,
  latestRevision,
  parseDocument,
  restoreRevision,
  serializeDocument,
} from '../../src/storage/budgetDocument';
import { updateIncome } from '../../src/domain';
import { testBudget } from '../fixtures';

const t0 = new Date('2026-11-28T10:00:00Z');
const t1 = new Date('2026-11-28T11:00:00Z');

describe('budget document', () => {
  it('round-trips through JSON', () => {
    const doc = createDocument('Test', testBudget, 'Neu', t0);
    expect(parseDocument(serializeDocument(doc))).toEqual(doc);
  });

  it('appends and restores versions without losing history', () => {
    const doc = createDocument('Test', testBudget, 'Neu', t0);
    const changed = appendRevision(doc, updateIncome(testBudget, 'income-1', { amount: 6000 }), 'Lohnerhöhung', t1);
    const restored = restoreRevision(changed, 1, t1);
    expect(restored.revisions.map((r) => r.version)).toEqual([1, 2, 3]);
    expect(latestRevision(restored).budget).toEqual(testBudget);
  });

  it('rejects broken files', () => {
    expect(() => parseDocument('{')).toThrow(InvalidDocumentError);
    const doc = createDocument('Test', testBudget, 'Neu', t0);
    const broken = { ...doc, revisions: [{ ...doc.revisions[0], version: 2 }] };
    expect(() => parseDocument(JSON.stringify(broken))).toThrow(InvalidDocumentError);
  });

  it('detects changes made elsewhere', () => {
    const doc = createDocument('Test', testBudget, 'Neu', t0);
    const elsewhere = appendRevision(doc, testBudget, '', t1);
    expect(isChangedElsewhere(doc, doc)).toBe(false);
    expect(isChangedElsewhere(doc, elsewhere)).toBe(true);
  });
});
