const chfFormat = new Intl.NumberFormat('de-CH', { style: 'currency', currency: 'CHF', maximumFractionDigits: 2, minimumFractionDigits: 0 });

/** CHF amount for texts produced by the domain (checks), e.g. «CHF 1’250». */
export const formatAmount = (value: number): string => chfFormat.format(value);
