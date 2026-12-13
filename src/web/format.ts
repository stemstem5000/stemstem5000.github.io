import { WEEKDAY_SHORT, weekdayIndex, type IsoDate } from '../domain';

const dateTimeFormat = new Intl.DateTimeFormat('de-CH', { dateStyle: 'medium', timeStyle: 'short' });

export const formatDateTime = (iso: string): string => dateTimeFormat.format(new Date(iso));

/** «Fr 18.12.» */
export const formatDay = (date: IsoDate): string => {
  const [, m, d] = date.split('-');
  return `${WEEKDAY_SHORT[weekdayIndex(date)]} ${Number(d)}.${Number(m)}.`;
};

/** «18.12.2026» */
export const formatDate = (date: IsoDate): string => {
  const [y, m, d] = date.split('-');
  return `${Number(d)}.${Number(m)}.${y}`;
};

/** «heute», «vor 3 Tagen», «vor 5 Wochen» */
export const formatAgo = (days: number): string => {
  if (days <= 0) return 'heute';
  if (days === 1) return 'gestern';
  if (days < 21) return `vor ${days} Tagen`;
  if (days < 75) return `vor ${Math.round(days / 7)} Wochen`;
  return `vor ${Math.round(days / 30)} Monaten`;
};
