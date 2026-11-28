export const sum = (values: number[]): number => values.reduce((total, value) => total + value, 0);

/** Rounds to cents to avoid floating point noise like 0.30000000000000004. */
export const roundCents = (value: number): number => Math.round(value * 100) / 100;
