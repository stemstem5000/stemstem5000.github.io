import { describe, expect, it } from 'vitest';
import { addDays, dateRange, daysBetween, isIsoDate, isoWeek, localToday, weekdayIndex } from '../../src/domain';

describe('dates', () => {
  it('adds days across months, years and daylight saving time', () => {
    expect(addDays('2026-12-30', 3)).toBe('2027-01-02');
    expect(addDays('2027-03-27', 2)).toBe('2027-03-29');
    expect(addDays('2026-03-01', -1)).toBe('2026-02-28');
  });

  it('counts days between dates', () => {
    expect(daysBetween('2026-12-14', '2026-12-28')).toBe(14);
    expect(daysBetween('2026-12-28', '2026-12-14')).toBe(-14);
  });

  it('knows weekdays (Monday = 0) and ISO weeks', () => {
    expect(weekdayIndex('2026-12-14')).toBe(0);
    expect(weekdayIndex('2026-12-20')).toBe(6);
    expect(isoWeek('2026-12-14')).toBe(51);
    expect(isoWeek('2027-01-01')).toBe(53);
    expect(isoWeek('2027-01-04')).toBe(1);
  });

  it('validates dates and builds ranges', () => {
    expect(isIsoDate('2026-02-29')).toBe(false);
    expect(isIsoDate('2028-02-29')).toBe(true);
    expect(isIsoDate('14.12.2026')).toBe(false);
    expect(dateRange('2026-12-31', 3)).toEqual(['2026-12-31', '2027-01-01', '2027-01-02']);
  });

  it('takes today from local time', () => {
    expect(localToday(new Date(2026, 11, 13, 23, 59))).toBe('2026-12-13');
  });
});
