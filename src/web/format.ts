const chfFormat = new Intl.NumberFormat('de-CH', { style: 'currency', currency: 'CHF', maximumFractionDigits: 0 });
const percentFormat = new Intl.NumberFormat('de-CH', { style: 'percent', maximumFractionDigits: 1 });
const dateTimeFormat = new Intl.DateTimeFormat('de-CH', { dateStyle: 'medium', timeStyle: 'short' });

export const formatChf = (value: number): string => chfFormat.format(value);
export const formatPercent = (value: number): string => percentFormat.format(value);
export const formatDateTime = (iso: string): string => dateTimeFormat.format(new Date(iso));
