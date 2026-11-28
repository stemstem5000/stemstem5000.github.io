import { z } from 'zod';
import type { Budget } from './budget';
import { validateBudget } from './validation';

/**
 * Imports a budget from a link of the Finanzfluss flow diagram calculator
 * (…/rechner/flussdiagramm/?i=[…]&c=[…]). The link is parsed locally;
 * nothing is fetched.
 */

const entry = z.object({ n: z.string(), v: z.number() });
const incomesParam = z.array(entry);
const categoriesParam = z.array(entry.extend({ po: z.array(entry).optional() }));

export class ImportError extends Error {
  override name = 'ImportError';
}

const readParam = <T>(params: URLSearchParams, key: string, schema: z.ZodType<T>): T => {
  const raw = params.get(key);
  if (raw === null) throw new ImportError(`Der Link enthält keinen Parameter «${key}».`);
  let json: unknown;
  try {
    json = JSON.parse(raw);
  } catch {
    throw new ImportError(`Parameter «${key}» ist kein gültiges JSON.`);
  }
  const result = schema.safeParse(json);
  if (!result.success) throw new ImportError(`Parameter «${key}» hat ein unerwartetes Format.`);
  return result.data;
};

export const importFinanzflussLink = (link: string): Budget => {
  let url: URL;
  try {
    url = new URL(link.trim());
  } catch {
    throw new ImportError('Das ist kein gültiger Link.');
  }

  const incomes = readParam(url.searchParams, 'i', incomesParam);
  const categories = readParam(url.searchParams, 'c', categoriesParam);

  const budget: Budget = {
    incomes: incomes.map((income, i) => ({ id: `income-${i + 1}`, name: income.n.trim(), amount: income.v })),
    categories: categories.map((category, c) => {
      const items = (category.po ?? []).map((item, i) => ({ id: `item-${c + 1}-${i + 1}`, name: item.n.trim(), amount: item.v }));
      return { id: `category-${c + 1}`, name: category.n.trim(), amount: items.length > 0 ? 0 : category.v, items };
    }),
  };

  const result = validateBudget(budget);
  if (!result.ok) throw new ImportError(`Import ungültig: ${result.issues.slice(0, 3).map((i) => `${i.path}: ${i.message}`).join('; ')}`);
  return result.budget;
};
