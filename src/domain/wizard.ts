import type { Budget, Category } from './budget';
import { sum } from './math';

/**
 * Guided setup of a new budget: answers, suggested splits and the budget
 * built from them. All amounts are CHF per month.
 */

// Split models

/** The three pots every franc of income goes into. */
export type Pot = 'needs' | 'wants' | 'savings';

export interface SplitModel {
  id: 'classic' | 'highFixed' | 'saver';
  name: string;
  /** Shares of income per pot; they add up to 1. */
  shares: Record<Pot, number>;
  summary: string;
  suitedFor: string;
}

export const SPLIT_MODELS: SplitModel[] = [
  {
    id: 'classic',
    name: '50 / 30 / 20 – der Klassiker',
    shares: { needs: 0.5, wants: 0.3, savings: 0.2 },
    summary: 'Die Hälfte für das Nötige, knapp ein Drittel für das, was dir Freude macht, und ein Fünftel für deine Zukunft.',
    suitedFor: 'Ein guter Startpunkt, wenn deine Fixkosten etwa die Hälfte deines Einkommens ausmachen.',
  },
  {
    id: 'highFixed',
    name: '60 / 20 / 20 – hohe Fixkosten',
    shares: { needs: 0.6, wants: 0.2, savings: 0.2 },
    summary: 'Die Fixkosten dürfen mehr Platz einnehmen; gespart wird gleich viel, dafür bleibt weniger für Freizeit.',
    suitedFor: 'Passt bei hoher Miete, etwa in einer Stadt, oder wenn du für mehrere Personen aufkommst.',
  },
  {
    id: 'saver',
    name: '50 / 20 / 30 – Sparfokus',
    shares: { needs: 0.5, wants: 0.2, savings: 0.3 },
    summary: 'Ein knappes Drittel geht in die Zukunft; dafür gibst du für Freizeit und Lebensstil bewusst weniger aus.',
    suitedFor: 'Für ein konkretes Ziel: Vermögen aufbauen, früher in Pension gehen oder ein Eigenheim finanzieren.',
  },
];

export const POT_INFO: Record<Pot, { name: string; explanation: string }> = {
  needs: {
    name: 'Fixkosten & Grundbedarf',
    explanation: 'Alles, was du zum Leben brauchst und kaum kurzfristig ändern kannst: Wohnen, Krankenkasse, Steuern, Lebensmittel, Arbeitsweg.',
  },
  wants: {
    name: 'Lebensstil & Rückstellungen',
    explanation: 'Was dein Leben schön macht – Freizeit, Auswärts essen, Ferien, Kleider – und Geld, das du für unregelmässige Ausgaben zurücklegst.',
  },
  savings: {
    name: 'Sparen & Vorsorge',
    explanation: 'Geld für deine Zukunft: Notgroschen für Unvorhergesehenes, Säule 3a für das Alter und Anlagen für langfristigen Vermögensaufbau.',
  },
};

/** Recommends a model from the share of income the fixed costs take. */
export const recommendModel = (fixedShare: number): SplitModel['id'] => (fixedShare > 0.55 ? 'highFixed' : 'classic');

export const modelById = (id: SplitModel['id']): SplitModel => SPLIT_MODELS.find((m) => m.id === id)!;

// Questions

export interface WizardField<K extends string> {
  key: K;
  label: string;
  hint: string;
}

export type FixedKey = 'housing' | 'healthInsurance' | 'taxes' | 'groceries' | 'mobility' | 'communication' | 'insurance';

export const FIXED_FIELDS: WizardField<FixedKey>[] = [
  { key: 'housing', label: 'Wohnen', hint: 'Miete inkl. Nebenkosten. Faustregel: höchstens rund ein Drittel deines Einkommens.' },
  { key: 'healthInsurance', label: 'Krankenkasse', hint: 'Monatliche Prämien für Grund- und Zusatzversicherung.' },
  { key: 'taxes', label: 'Steuern', hint: 'Wird dir keine Quellensteuer abgezogen, legst du die Steuern am besten monatlich zurück. Eine Schätzung liefert der Steuerrechner deines Kantons.' },
  { key: 'groceries', label: 'Lebensmittel & Haushalt', hint: 'Einkäufe für Essen zuhause, Drogerie und Haushalt.' },
  { key: 'mobility', label: 'Mobilität', hint: 'ÖV-Abo oder Auto inkl. Versicherung, Benzin und Parkplatz.' },
  { key: 'communication', label: 'Handy, Internet & TV', hint: 'Abos, die du für den Alltag brauchst.' },
  { key: 'insurance', label: 'Weitere Versicherungen', hint: 'Hausrat- und Privathaftpflicht und ähnliche.' },
];

export type SavingsKey = 'emergencyFund' | 'pillar3a' | 'investing';

export const SAVINGS_FIELDS: WizardField<SavingsKey>[] = [
  { key: 'emergencyFund', label: 'Notgroschen', hint: 'Reserve für Unvorhergesehenes wie Jobverlust oder eine grosse Reparatur. Üblich sind 3–6 Monatsausgaben auf einem separaten Sparkonto. Ist er voll, fliesst dieser Betrag ins Anlegen.' },
  { key: 'pillar3a', label: 'Säule 3a', hint: 'Private Vorsorge mit Steuervorteil: Einzahlungen kannst du vom steuerbaren Einkommen abziehen, das Geld ist bis kurz vor der Pensionierung gebunden. Pro Jahr gibt es einen Maximalbetrag; den aktuellen Wert kennt deine Bank.' },
  { key: 'investing', label: 'Anlegen', hint: 'Langfristiger Vermögensaufbau, z. B. mit einem breit gestreuten ETF. Nur Geld, das du mehrere Jahre nicht brauchst.' },
];

export type LifestyleKey = 'holidays' | 'clothes' | 'gifts' | 'unexpected' | 'leisure' | 'eatingOut';

export const RESERVE_FIELDS: WizardField<LifestyleKey>[] = [
  { key: 'holidays', label: 'Ferien', hint: 'Jahresbudget für Ferien geteilt durch 12.' },
  { key: 'clothes', label: 'Kleider', hint: 'Kleider und Schuhe übers Jahr verteilt.' },
  { key: 'gifts', label: 'Geschenke', hint: 'Geburtstage, Weihnachten, Hochzeiten.' },
  { key: 'unexpected', label: 'Gesundheit & Unvorhergesehenes', hint: 'Franchise und Selbstbehalt, Zahnarzt, Brille, kleinere Reparaturen.' },
];

export const LIFESTYLE_FIELDS: WizardField<LifestyleKey>[] = [
  { key: 'leisure', label: 'Freizeit & Hobbys', hint: 'Sport, Kultur, Ausgang, Hobbys.' },
  { key: 'eatingOut', label: 'Auswärts essen', hint: 'Restaurant, Take-away, Kaffee unterwegs.' },
];

/** How a suggested lifestyle amount is split (weights add up to 1). */
const LIFESTYLE_WEIGHTS: Record<LifestyleKey, number> = {
  holidays: 0.25,
  clothes: 0.1,
  gifts: 0.05,
  unexpected: 0.15,
  leisure: 0.25,
  eatingOut: 0.2,
};

export interface WizardAnswers {
  monthlySalary: number;
  salaryPaymentsPerYear: number;
  otherIncome: number;
  fixed: Record<FixedKey, number>;
  modelId: SplitModel['id'];
  savings: Record<SavingsKey, number>;
  lifestyle: Record<LifestyleKey, number>;
}

// Calculations

const round10 = (value: number): number => Math.round(value / 10) * 10;
const floor10 = (value: number): number => Math.floor(value / 10) * 10;

/** Monthly income; extra salaries (13th, 14th) are spread over 12 months. */
export const monthlyIncome = (a: Pick<WizardAnswers, 'monthlySalary' | 'salaryPaymentsPerYear' | 'otherIncome'>): number =>
  Math.round((a.monthlySalary * a.salaryPaymentsPerYear) / 12) + a.otherIncome;

export const total = <K extends string>(amounts: Record<K, number>): number => sum(Object.values<number>(amounts));

/**
 * Suggested savings for the model's savings share. Without a full emergency
 * fund, half goes there first; pillar 3a gets most of the rest, up to roughly
 * the yearly maximum spread over 12 months.
 */
export const PILLAR_3A_MONTHLY_GUIDE = 600;

export const suggestSavings = (model: SplitModel, income: number, hasEmergencyFund: boolean): Record<SavingsKey, number> => {
  const target = Math.round(income * model.shares.savings);
  const emergencyFund = hasEmergencyFund ? 0 : round10(target / 2);
  const rest = target - emergencyFund;
  const pillar3a = Math.min(round10(rest * 0.6), PILLAR_3A_MONTHLY_GUIDE);
  return { emergencyFund, pillar3a, investing: rest - pillar3a };
};

/** Splits what is left into reserves and lifestyle; the rounding rest goes to «Unvorhergesehenes». */
export const suggestLifestyle = (available: number): Record<LifestyleKey, number> => {
  const amount = Math.max(0, available);
  const keys = Object.keys(LIFESTYLE_WEIGHTS) as LifestyleKey[];
  const result = Object.fromEntries(keys.map((k) => [k, floor10(amount * LIFESTYLE_WEIGHTS[k])])) as Record<LifestyleKey, number>;
  result.unexpected += Math.round(amount - total(result));
  return result;
};

export interface PotComparison {
  pot: Pot;
  actual: number;
  actualShare: number;
  targetShare: number;
  target: number;
}

export const comparePots = (a: WizardAnswers): PotComparison[] => {
  const income = monthlyIncome(a);
  const actual: Record<Pot, number> = { needs: total(a.fixed), wants: total(a.lifestyle), savings: total(a.savings) };
  const shares = modelById(a.modelId).shares;
  return (['needs', 'wants', 'savings'] as const).map((pot) => ({
    pot,
    actual: actual[pot],
    actualShare: income > 0 ? actual[pot] / income : 0,
    targetShare: shares[pot],
    target: Math.round(income * shares[pot]),
  }));
};

// Building the budget

const category = (id: string, name: string, fields: WizardField<string>[], amounts: Record<string, number>): Category | undefined => {
  const items = fields
    .filter((f) => (amounts[f.key] ?? 0) > 0)
    .map((f) => ({ id: `${id}-${f.key}`, name: f.label, amount: amounts[f.key]! }));
  return items.length > 0 ? { id, name, amount: 0, items } : undefined;
};

export const budgetFromWizard = (a: WizardAnswers): Budget => {
  const incomes = [
    { id: 'income-salary', name: 'Lohn', amount: Math.round((a.monthlySalary * a.salaryPaymentsPerYear) / 12) },
    ...(a.otherIncome > 0 ? [{ id: 'income-other', name: 'Weitere Einnahmen', amount: a.otherIncome }] : []),
  ];
  const categories = [
    category('fixed', 'Fixkosten', FIXED_FIELDS, a.fixed),
    category('savings', 'Sparen & Vorsorge', SAVINGS_FIELDS, a.savings),
    category('reserves', 'Rückstellungen', RESERVE_FIELDS, a.lifestyle),
    category('lifestyle', 'Freizeit & Lebensstil', LIFESTYLE_FIELDS, a.lifestyle),
  ].filter((c): c is Category => c !== undefined);
  return { incomes, categories };
};
