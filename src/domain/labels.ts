import type { Effort, EntryKind, Frequency } from './mealPlan';

export const FREQUENCIES: Frequency[] = ['often', 'regular', 'occasional', 'rare'];
export const EFFORTS: Effort[] = ['quick', 'normal', 'elaborate'];

/** Target interval in days between two servings of a meal. */
export const FREQUENCY_DAYS: Record<Frequency, number> = {
  often: 7,
  regular: 17,
  occasional: 30,
  rare: 75,
};

export const FREQUENCY_LABELS: Record<Frequency, string> = {
  often: 'Oft (~wöchentlich)',
  regular: 'Regelmässig (~2–3 Wochen)',
  occasional: 'Gelegentlich (~monatlich)',
  rare: 'Selten (~alle 2–3 Monate)',
};

export const EFFORT_LABELS: Record<Effort, string> = {
  quick: 'Schnell',
  normal: 'Normal',
  elaborate: 'Aufwändig',
};

/** Labels for the most effort allowed in a slot. */
export const MAX_EFFORT_LABELS: Record<Effort, string> = {
  quick: 'nur schnell',
  normal: 'bis normal',
  elaborate: 'auch aufwändig',
};

export const ENTRY_KIND_LABELS: Record<Exclude<EntryKind, 'meal'>, string> = {
  out: 'Auswärts / nichts',
  leftovers: 'Reste',
};

export const WEEKDAY_NAMES = ['Montag', 'Dienstag', 'Mittwoch', 'Donnerstag', 'Freitag', 'Samstag', 'Sonntag'];
export const WEEKDAY_SHORT = ['Mo', 'Di', 'Mi', 'Do', 'Fr', 'Sa', 'So'];

export const effortRank = (effort: Effort): number => EFFORTS.indexOf(effort);
