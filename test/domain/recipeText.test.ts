import { describe, expect, it } from 'vitest';
import { createExamplePlan, ingredientLines, splitRecipe, validateMealPlan } from '../../src/domain';
import { testPlan } from '../fixtures';

const OLD = 'Für 4 Personen\n\nZutaten\n- 400 g Pasta\n- 1 Zwiebel\n\nZubereitung\n1. Kochen.\n2. Essen.';

describe('recipe text', () => {
  it('is split at its headings', () => {
    expect(splitRecipe(OLD)).toEqual({ ingredients: 'Für 4 Personen\n- 400 g Pasta\n- 1 Zwiebel', recipe: '1. Kochen.\n2. Essen.' });
  });

  it('stays preparation without both headings', () => {
    expect(splitRecipe('Einfach kochen.')).toEqual({ ingredients: '', recipe: 'Einfach kochen.' });
    expect(splitRecipe('Zutaten\n- Reis')).toEqual({ ingredients: '', recipe: 'Zutaten\n- Reis' });
  });

  it('shows ingredients without list markers, with headings', () => {
    expect(ingredientLines('Für 4 Personen\n- 400 g Pasta\n\nFür die Sauce:\n* 1 Zwiebel')).toEqual([
      { kind: 'note', text: 'Für 4 Personen' },
      { kind: 'item', text: '400 g Pasta' },
      { kind: 'heading', text: 'Für die Sauce' },
      { kind: 'item', text: '1 Zwiebel' },
    ]);
  });

  it('is split in meals saved before the ingredients field', () => {
    const old = { ...testPlan, meals: testPlan.meals.map(({ ingredients: _i, ...m }, i) => (i === 0 ? { ...m, recipe: OLD } : m)) };
    const result = validateMealPlan(old);
    expect(result.ok).toBe(true);
    if (!result.ok) return;
    expect(result.plan.meals[0]).toMatchObject({ ingredients: 'Für 4 Personen\n- 400 g Pasta\n- 1 Zwiebel', recipe: '1. Kochen.\n2. Essen.' });
    expect(result.plan.meals[1]!.ingredients).toBe('');
  });

  it('keeps meals that have the field as they are', () => {
    const plan = { ...testPlan, meals: testPlan.meals.map((m, i) => (i === 0 ? { ...m, recipe: OLD } : m)) };
    const result = validateMealPlan(plan);
    expect(result.ok && result.plan.meals[0]!.recipe).toBe(OLD);
  });

  it('is split in the examples', () => {
    const curry = createExamplePlan().meals.find((m) => m.name.startsWith('Gemüsecurry'))!;
    expect(curry.ingredients).toContain('400 ml Kokosmilch');
    expect(curry.recipe.startsWith('1. Reis')).toBe(true);
  });
});
