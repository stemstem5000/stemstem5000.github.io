export const sum = (values: Iterable<number>): number => {
  let total = 0;
  for (const value of values) total += value;
  return total;
};

/** Compound growth factor over `years` at the given annual `rate`. */
export const growthFactor = (rate: number, years: number): number => (1 + rate) ** years;

/** Division that yields 0 instead of NaN/Infinity for a zero divisor. */
export const safeDivide = (numerator: number, denominator: number): number =>
  denominator === 0 ? 0 : numerator / denominator;

export const approximatelyEqual = (a: number, b: number, tolerance = 1e-6): boolean =>
  Math.abs(a - b) <= tolerance * Math.max(1, Math.abs(a), Math.abs(b));

export const mapValues = <T, R>(
  record: Record<string, T>,
  fn: (value: T, key: string) => R,
): Record<string, R> =>
  Object.fromEntries(Object.entries(record).map(([key, value]) => [key, fn(value, key)]));
