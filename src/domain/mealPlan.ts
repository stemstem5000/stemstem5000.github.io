import type { IsoDate } from './dates';

/**
 * Core data model: everything the user enters. What is due, when a meal was
 * last eaten and the suggestions are derived from it and never stored.
 */

/** How often a meal should come up roughly. */
export type Frequency = 'often' | 'regular' | 'occasional' | 'rare';

/** How much work a meal is. */
export type Effort = 'quick' | 'normal' | 'elaborate';

export interface Meal {
  id: string;
  name: string;
  frequency: Frequency;
  effort: Effort;
  /** Free labels such as «vegetarisch» or «Fisch»; suggestions avoid the same label on neighbouring days. */
  tags: string[];
  /** Slots the meal fits into (e.g. only «Abend»); empty means every slot. */
  slotIds: string[];
  /** False pauses the meal: it stays in the repertoire and history but is not suggested. */
  active: boolean;
  /** When it was last cooked before it appears in the plan, so suggestions start from a sensible point. */
  lastCooked: IsoDate | null;
  note: string;
  /** The ingredients, one per line. */
  ingredients: string;
  /** The preparation as plain text: steps, links. */
  recipe: string;
  /** A photo of the dish, kept apart from the plan (see the photo stores); null if there is none. */
  photoId: string | null;
  /**
   * Set for a recipe imported from another household: name, effort, tags,
   * recipe and photo come from there and cannot be changed here; how often and
   * when it is planned stays this household's choice.
   */
  source: MealSource | null;
  /** Set while this household's own meal is published for the others. */
  published: Publication | null;
}

/** Where an imported meal comes from, and which version of it is here. */
export interface MealSource {
  householdId: string;
  recipeId: string;
  version: number;
}

export interface Publication {
  recipeId: string;
  /** The meal's photo when it was last published, to notice a new one. */
  photoId: string | null;
}

/** A recipe as one household publishes it for the others. */
export interface SharedRecipe {
  householdId: string;
  recipeId: string;
  /** Grows with every publication; an imported copy never goes back to a lower one. */
  version: number;
  name: string;
  effort: Effort;
  tags: string[];
  ingredients: string;
  recipe: string;
  /** A public photo (see the public photo store); null if there is none. */
  photoId: string | null;
}

/** A meal of the day, e.g. «Mittag» or «Abend». */
export interface Slot {
  id: string;
  name: string;
}

/** A slot that is planned on a weekday, with the most effort that fits on that day. */
export interface SlotRule {
  slotId: string;
  maxEffort: Effort;
}

export interface Settings {
  /** In the order they happen during the day. */
  slots: Slot[];
  /** Seven entries, Monday first: which slots are planned on that weekday. */
  week: SlotRule[][];
  /** How many days ahead the plan reaches. */
  horizonDays: number;
  /** A meal is not suggested again within this many days. */
  minRepeatDays: number;
}

/** What is in a slot on a day: a meal, eating out (or nothing) or leftovers. */
export type EntryKind = 'meal' | 'out' | 'leftovers';

export interface PlanEntry {
  date: IsoDate;
  slotId: string;
  kind: EntryKind;
  /** Set exactly when kind is «meal». */
  mealId: string | null;
  /** Pinned entries were chosen by hand; a new suggestion leaves them alone. */
  pinned: boolean;
}

/**
 * Everything in one file. Entries in the past are the history: a meal planned
 * on a past day counts as eaten unless the entry is changed.
 */
export interface MealPlan {
  meals: Meal[];
  settings: Settings;
  entries: PlanEntry[];
}
