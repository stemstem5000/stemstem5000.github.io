import { splitRecipe } from './recipeText';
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

/** Two example recipes, so the meal list shows what a recipe looks like. */
const RECIPES: Record<string, string> = {
  'Gemüsecurry mit Reis': `Für 4 Personen

Zutaten
- 1 Zwiebel, 2 Knoblauchzehen, 1 Stück Ingwer
- 2 EL rote Currypaste
- 400 ml Kokosmilch
- 600 g Gemüse (z. B. Peperoni, Zucchetti, Blumenkohl)
- 1 Handvoll Spinat, Limette, Koriander
- 300 g Basmatireis

Zubereitung
1. Reis nach Packungsangabe kochen.
2. Zwiebel, Knoblauch und Ingwer fein hacken und in Öl andünsten.
3. Currypaste kurz mitrösten, mit Kokosmilch ablöschen.
4. Gemüse dazugeben und 10–12 Minuten köcheln lassen.
5. Spinat unterrühren, mit Limettensaft und Salz abschmecken, mit Koriander servieren.`,
  'Älplermagronen': `Für 4 Personen

Zutaten
- 400 g Kartoffeln, in Würfeln
- 300 g Hörnli
- 2 Zwiebeln in Ringen
- 2 dl Rahm, 1 dl Milch
- 150 g Bergkäse, gerieben
- Apfelmus dazu

Zubereitung
1. Kartoffeln in Salzwasser 5 Minuten kochen, Hörnli dazugeben und fertig kochen.
2. Zwiebeln in Butter goldbraun braten.
3. Rahm und Milch aufkochen, Käse darin schmelzen.
4. Abgetropfte Hörnli und Kartoffeln untermischen, mit Zwiebeln belegen.
5. Mit Apfelmus servieren.`,
};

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
    ...splitRecipe(RECIPES[name] ?? ''),
    photoId: null,
    source: null,
    published: null,
  })),
});
