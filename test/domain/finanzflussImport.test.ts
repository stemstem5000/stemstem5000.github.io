import { describe, expect, it } from 'vitest';
import { ImportError, importFinanzflussLink, summarizeBudget } from '../../src/domain';

const link = 'https://www.finanzfluss.de/rechner/flussdiagramm/?i=[{%22n%22:%22Gehalt%22,%22v%22:4000,%22p%22:100}]'
  + '&c=[{%22n%22:%22Miete%22,%22v%22:1500,%22p%22:37.5,%22ro%22:0,%22r%22:%22ref_costs_1%22,%22po%22:[]},'
  + '{%22n%22:%22Abos%22,%22v%22:45,%22ro%22:1,%22po%22:[{%22n%22:%22Musik+%2B+Video%22,%22v%22:25},{%22n%22:%22Handy%22,%22v%22:20}]}]';

describe('importFinanzflussLink', () => {
  it('reads incomes, categories and items', () => {
    const budget = importFinanzflussLink(link);
    expect(budget.incomes).toEqual([{ id: 'income-1', name: 'Gehalt', amount: 4000 }]);
    expect(budget.categories[0]).toMatchObject({ name: 'Miete', amount: 1500, items: [] });
    expect(budget.categories[1]!.items.map((i) => i.name)).toEqual(['Musik + Video', 'Handy']);
    expect(summarizeBudget(budget).expenses).toBe(1545);
  });

  it('rejects links without budget data', () => {
    expect(() => importFinanzflussLink('https://example.com/')).toThrow(ImportError);
    expect(() => importFinanzflussLink('kein link')).toThrow(ImportError);
  });
});
