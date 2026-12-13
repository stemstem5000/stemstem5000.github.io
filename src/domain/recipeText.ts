/**
 * A recipe has two parts: the ingredients, one per line, and the preparation
 * as free text. Recipes written before there were two fields are split at
 * their «Zutaten» and «Zubereitung» headings.
 */

export const MAX_INGREDIENTS_LENGTH = 5_000;

const INGREDIENTS_HEADING = /^\s*(zutaten|ingredients)\s*:?\s*$/i;
const PREPARATION_HEADING = /^\s*(zubereitung|anleitung|so geht'?s|preparation|instructions|method)\s*:?\s*$/i;

/** Splits one recipe text into ingredients and preparation; without both headings everything stays preparation. */
export const splitRecipe = (text: string): { ingredients: string; recipe: string } => {
  const lines = text.split('\n');
  const start = lines.findIndex((line) => INGREDIENTS_HEADING.test(line));
  const end = lines.findIndex((line, i) => i > start && PREPARATION_HEADING.test(line));
  if (start < 0 || end < 0) return { ingredients: '', recipe: text };
  const intro = lines.slice(0, start).join('\n').trim(); // e.g. «Für 4 Personen»
  const ingredients = lines.slice(start + 1, end).join('\n').trim();
  return {
    ingredients: [intro, ingredients].filter(Boolean).join('\n'),
    recipe: lines.slice(end + 1).join('\n').trim(),
  };
};

/**
 * One ingredient line as shown: without a list marker. A line ending in «:» is
 * a heading («Für die Sauce:»), one giving the servings («Für 4 Personen») a note.
 */
export type IngredientLine = { kind: 'item' | 'heading' | 'note'; text: string };

const SERVINGS = /^(für|for|ergibt|makes|serves)\s+(ca\.\s+)?\d/i;

export const ingredientLines = (ingredients: string): IngredientLine[] =>
  ingredients
    .split('\n')
    .map((line) => line.trim().replace(/^([-*•]|\d+[.)])\s+/, ''))
    .filter(Boolean)
    .map((text): IngredientLine => {
      if (text.endsWith(':')) return { kind: 'heading', text: text.slice(0, -1) };
      return { kind: SERVINGS.test(text) ? 'note' : 'item', text };
    });
