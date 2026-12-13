import type { Effort, Frequency, MealPlan } from './mealPlan';
import { createEmptyPlan } from './planEdits';

/** A starter repertoire to try the app with; everything can be changed or removed. */
const EXAMPLES: [name: string, frequency: Frequency, effort: Effort, tags: string[]][] = [
  ['Spaghetti Bolognese', 'often', 'normal', ['Pasta']],
  ['Gemüsecurry mit Reis', 'often', 'quick', ['vegetarisch']],
  ['Omelette mit Salat', 'often', 'quick', ['vegetarisch']],
  ['Älplermagronen', 'regular', 'normal', ['Pasta', 'vegetarisch']],
  ['Lachs mit Ofengemüse', 'regular', 'normal', ['Fisch']],
  ['Pizza selbstgemacht', 'regular', 'elaborate', ['vegetarisch']],
  ['Risotto', 'regular', 'normal', ['vegetarisch']],
  ['Tacos', 'regular', 'quick', []],
  ['Raclette', 'occasional', 'quick', ['vegetarisch']],
  ['Lasagne', 'occasional', 'elaborate', ['Pasta']],
  ['Zürcher Geschnetzeltes mit Rösti', 'occasional', 'elaborate', []],
  ['Fondue chinoise', 'rare', 'elaborate', []],
];

export const createExamplePlan = (): MealPlan => ({
  ...createEmptyPlan(),
  meals: EXAMPLES.map(([name, frequency, effort, tags], i) => ({
    id: `meal-${i + 1}`,
    name,
    frequency,
    effort,
    tags,
    slotIds: [],
    active: true,
    lastCooked: null,
    note: '',
  })),
});
