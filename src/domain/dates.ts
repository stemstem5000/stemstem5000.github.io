/**
 * Calendar dates as ISO strings (YYYY-MM-DD) without time or time zone.
 * Arithmetic is done in UTC so daylight saving time never shifts a day.
 */

export type IsoDate = string;

const DAY_MS = 24 * 60 * 60 * 1000;
const ISO_DATE = /^\d{4}-\d{2}-\d{2}$/;

const toUtc = (date: IsoDate): number => {
  const [y, m, d] = date.split('-').map(Number) as [number, number, number];
  return Date.UTC(y, m - 1, d);
};

const fromUtc = (ms: number): IsoDate => new Date(ms).toISOString().slice(0, 10);

export const isIsoDate = (value: string): boolean =>
  ISO_DATE.test(value) && fromUtc(toUtc(value)) === value;

/** Today on the user's device, in local time. */
export const localToday = (now: Date = new Date()): IsoDate =>
  `${now.getFullYear()}-${String(now.getMonth() + 1).padStart(2, '0')}-${String(now.getDate()).padStart(2, '0')}`;

export const addDays = (date: IsoDate, days: number): IsoDate => fromUtc(toUtc(date) + days * DAY_MS);

/** Whole days from `from` to `to` (negative if `to` is earlier). */
export const daysBetween = (from: IsoDate, to: IsoDate): number => Math.round((toUtc(to) - toUtc(from)) / DAY_MS);

/** 0 = Monday … 6 = Sunday. */
export const weekdayIndex = (date: IsoDate): number => (new Date(toUtc(date)).getUTCDay() + 6) % 7;

/** The consecutive dates starting at `start`. */
export const dateRange = (start: IsoDate, count: number): IsoDate[] =>
  Array.from({ length: Math.max(0, count) }, (_, i) => addDays(start, i));

/** ISO 8601 week number. */
export const isoWeek = (date: IsoDate): number => {
  const thursday = addDays(date, 3 - weekdayIndex(date));
  const firstThursday = addDays(`${thursday.slice(0, 4)}-01-04`, 3 - weekdayIndex(`${thursday.slice(0, 4)}-01-04`));
  return 1 + Math.round(daysBetween(firstThursday, thursday) / 7);
};
