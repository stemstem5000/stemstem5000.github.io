import { mkdtempSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { describe, expect, it } from 'vitest';
import { examplePlan } from '../../src/server/examplePlan';
import { loadInitialPlan } from '../../src/server/initialPlan';
import { testPlan } from '../fixtures';

const tempFile = (content: string) => {
  const path = join(mkdtempSync(join(tmpdir(), 'finanzapp-')), 'seed.json');
  writeFileSync(path, content);
  return path;
};

describe('loadInitialPlan', () => {
  it('falls back to the example plan without a seed file', () => {
    expect(loadInitialPlan('/does/not/exist.json')).toEqual({ plan: examplePlan, source: 'Beispielplan' });
  });

  it('loads a valid seed file', () => {
    expect(loadInitialPlan(tempFile(JSON.stringify(testPlan))).plan).toEqual(testPlan);
  });

  it('rejects an invalid seed file with a helpful message', () => {
    const path = tempFile(JSON.stringify({ ...testPlan, assets: [] }));
    expect(() => loadInitialPlan(path)).toThrow(/ungültig[\s\S]*assets/);
  });
});
