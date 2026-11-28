/** Categorical slots in fixed order: colour follows the category's position, never its size. */
const SERIES_VARS = ['--series-1', '--series-2', '--series-3', '--series-4', '--series-5', '--series-6', '--series-7', '--series-8'];

export const categoryColor = (index: number): string => `var(${SERIES_VARS[index % SERIES_VARS.length]})`;
