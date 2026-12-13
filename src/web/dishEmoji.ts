/**
 * A symbol for a meal without photo, guessed from its name and tags. The word
 * that comes first in the name decides («Omelette mit Salat» is an omelette);
 * if two rules match at the same place, the one listed first wins (ramen
 * before soup). Broad groups such as vegetables only count if nothing else fits.
 */

const RULES: [RegExp, string][] = [
  [/ramen|pho\b|nudelsuppe|udon|noodle|soba|pad thai|chow mein|lo mein|mie goreng|dan ?dan|biang/, '🍜'],
  [/sushi|maki/, '🍣'],
  [/pizza|flammkuchen/, '🍕'],
  [/burger/, '🍔'],
  [/taco|burrito|wrap|quesadilla|fajita|enchilada/, '🌮'],
  [/dumpling|gyoza|maultasche|ravioli|pierogi|momo/, '🥟'],
  [/falafel|hummus/, '🧆'],
  [/curry|dal\b|daal|dhal|tikka|masala/, '🍛'],
  [/spaghetti|pasta|nudel|lasagne|hörnli|magronen|penne|tagliatelle|gnocchi|spätzli|spätzle|carbonara|bolognese|makkaroni/, '🍝'],
  [/crevette|garnele|shrimp|scampi|meeresfrücht/, '🍤'],
  [/fisch|lachs|thunfisch|forelle|kabeljau|dorsch|egli|zander|seelachs|sardine/, '🐟'],
  [/suppe|eintopf|minestrone|brühe|gulasch|chili|ragout|bouillon/, '🍲'],
  [/salat|bowl/, '🥗'],
  [/risotto|reis|rice|paella|pilaw|biryani|bibimbap|nasi goreng|donburi|onigiri/, '🍚'],
  [/pfannkuchen|crêpe|crepe|pancake/, '🥞'],
  [/omelette|rührei|spiegelei|frittata|shakshuka|\bei(er)?\b|\begg/, '🍳'],
  [/poulet|huhn|hähnchen|hühner|chicken|pute|truthahn/, '🍗'],
  [/wurst|cervelat|hot ?dog|bratwurst/, '🌭'],
  [/steak|rind|schnitzel|braten|geschnetzelt|fleisch|hackbraten|lamm|schwein/, '🥩'],
  [/fondue chinoise|hot ?pot/, '🍲'],
  [/fondue|raclette|käse/, '🧀'],
  [/kartoffel|rösti|gratin|pommes|ofenkartoffel/, '🥔'],
  [/sandwich|toast|brot|bruschetta/, '🥪'],
  [/kuchen|dessert|tarte|muffin|waffel/, '🍰'],
];

/** Only if no rule above fits. */
const FALLBACK: [RegExp, string][] = [
  [/gemüse|vegetarisch|vegan|tofu|linsen|bohnen|kichererbsen/, '🥦'],
];

/** The rule matching earliest in the text; ties go to the rule listed first. */
const earliest = (rules: [RegExp, string][], text: string): string | undefined => {
  let best: { index: number; emoji: string } | undefined;
  for (const [pattern, emoji] of rules) {
    const index = text.search(pattern);
    if (index >= 0 && (best === undefined || index < best.index)) best = { index, emoji };
  }
  return best?.emoji;
};

/** The symbol for the meal, or undefined if nothing fits (then its first letter is shown). */
export const dishEmoji = (name: string, tags: readonly string[] = []): string | undefined => {
  // The name decides first; tags only if the name says nothing.
  const texts = [name, tags.join(' ')].map((t) => t.toLocaleLowerCase('de'));
  for (const rules of [RULES, FALLBACK]) {
    for (const text of texts) {
      const emoji = earliest(rules, text);
      if (emoji) return emoji;
    }
  }
  return undefined;
};
