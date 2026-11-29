import { useState, type ReactNode } from 'react';
import {
  defaultWizardAnswers,
  evaluatePlan,
  planFromWizard,
  retirementYearOf,
  validatePlan,
  type FinancialPlan,
  type InvestmentAnswer,
  type SavingsAnswer,
  type WizardAnswers,
} from '../../domain';
import { formatChf, formatPercent } from '../format';
import { NumberField } from './NumberField';

/**
 * Guided setup of a new client: one topic per step, with sensible defaults.
 * Answers are kept as a draft (fields may still be empty) and turned into a
 * validated plan at the end.
 */

type Optional<T> = { [K in keyof T]?: T[K] | undefined };

interface Draft {
  name: string;
  birthYear?: number | undefined;
  retirementAge?: number | undefined;
  monthlyNetSalary?: number | undefined;
  salaryPaymentsPerYear: number;
  emergencyFund: Optional<SavingsAnswer>;
  hasPillar3a: boolean | undefined;
  pillar3a: Optional<SavingsAnswer>;
  investments: Optional<InvestmentAnswer>[];
  withdrawalRate?: number | undefined;
  inflation?: number | undefined;
  statePensionReplacementRate?: number | undefined;
  targetReplacementRate?: number | undefined;
}

const isAmount = (value: number | undefined): value is number => value !== undefined && Number.isFinite(value) && value >= 0;
const isRate = (value: number | undefined): value is number =>
  value !== undefined && Number.isFinite(value) && value > -1 && value <= 1;

const isSavings = (s: Optional<SavingsAnswer>): s is SavingsAnswer =>
  isAmount(s.balance) && isAmount(s.monthlyContribution) && isRate(s.expectedReturn);

const isInvestment = (i: Optional<InvestmentAnswer>): i is InvestmentAnswer =>
  (i.name ?? '').trim() !== '' && isSavings(i);

const initialDraft = (name: string): Draft => {
  const defaults = defaultWizardAnswers();
  return {
    ...defaults,
    name,
    hasPillar3a: undefined,
    pillar3a: { balance: undefined, monthlyContribution: undefined, expectedReturn: undefined },
  };
};

const toAnswers = (d: Draft): WizardAnswers | undefined => {
  const { birthYear, retirementAge, monthlyNetSalary, withdrawalRate, inflation } = d;
  const { statePensionReplacementRate, targetReplacementRate } = d;
  const ok =
    birthYear !== undefined && retirementAge !== undefined && isAmount(monthlyNetSalary) &&
    isSavings(d.emergencyFund) && (d.hasPillar3a === false || isSavings(d.pillar3a)) &&
    d.investments.every(isInvestment) && isRate(withdrawalRate) && isRate(inflation) &&
    isAmount(statePensionReplacementRate) && isAmount(targetReplacementRate);
  if (!ok) return undefined;
  return {
    birthYear, retirementAge, monthlyNetSalary, salaryPaymentsPerYear: d.salaryPaymentsPerYear,
    emergencyFund: d.emergencyFund as SavingsAnswer,
    pillar3a: d.hasPillar3a ? (d.pillar3a as SavingsAnswer) : undefined,
    investments: d.investments as InvestmentAnswer[],
    withdrawalRate, inflation, statePensionReplacementRate, targetReplacementRate,
  };
};

interface StepProps {
  draft: Draft;
  update: (changes: Partial<Draft>) => void;
  currentYear: number;
}

interface Step {
  title: string;
  intro: string;
  /** Why the step cannot be finished yet, or undefined if it can. */
  blocker: (draft: Draft, currentYear: number) => string | undefined;
  Body: (props: StepProps) => ReactNode;
}

const SavingsFields = ({ value, onChange, returnLabel }: {
  value: Optional<SavingsAnswer>;
  onChange: (value: Optional<SavingsAnswer>) => void;
  returnLabel: string;
}) => (
  <div className="wizard-fields">
    <NumberField label="Stand heute" unit="CHF" value={value.balance} onChange={(v) => onChange({ ...value, balance: v })} />
    <NumberField label="Sparen pro Monat" unit="CHF" value={value.monthlyContribution}
      onChange={(v) => onChange({ ...value, monthlyContribution: v })} />
    <NumberField label={returnLabel} percent value={value.expectedReturn} onChange={(v) => onChange({ ...value, expectedReturn: v })} />
  </div>
);

const STEPS: Step[] = [
  {
    title: 'Person',
    intro: 'Aus Geburtsjahr und Pensionsalter ergibt sich, bis wann gerechnet wird.',
    blocker: (d, year) => {
      if (d.birthYear === undefined || d.birthYear < 1900 || d.birthYear > year) return 'Bitte ein gültiges Geburtsjahr eingeben.';
      if (d.retirementAge === undefined || d.retirementAge < 40 || d.retirementAge > 80) return 'Bitte ein Pensionsalter zwischen 40 und 80 eingeben.';
      if (retirementYearOf({ birthYear: d.birthYear, retirementAge: d.retirementAge }) <= year) return 'Die Pensionierung muss in der Zukunft liegen.';
      return undefined;
    },
    Body: ({ draft, update }) => (
      <>
        <label className="field">
          <span className="field__label">Name</span>
          <input value={draft.name} onChange={(e) => update({ name: e.target.value })} maxLength={100} />
        </label>
        <div className="wizard-fields">
          <NumberField label="Geburtsjahr" value={draft.birthYear} optional onChange={(v) => update({ birthYear: v })} />
          <NumberField label="Pensionsalter" unit="Jahre" value={draft.retirementAge} optional onChange={(v) => update({ retirementAge: v })} />
        </div>
        {draft.birthYear !== undefined && draft.retirementAge !== undefined && (
          <p className="muted">Pensionierung im Jahr {retirementYearOf({ birthYear: draft.birthYear, retirementAge: draft.retirementAge })}.</p>
        )}
      </>
    ),
  },
  {
    title: 'Einkommen',
    intro: 'Der Nettolohn ist die Basis für Sparquote, AHV/PK und den Bedarf im Alter.',
    blocker: (d) => (isAmount(d.monthlyNetSalary) ? undefined : 'Bitte den Nettolohn pro Monat eingeben.'),
    Body: ({ draft, update }) => (
      <div className="wizard-fields">
        <NumberField label="Nettolohn pro Monat" unit="CHF" value={draft.monthlyNetSalary} optional
          onChange={(v) => update({ monthlyNetSalary: v })} />
        <label className="field">
          <span className="field__label">Monatslöhne pro Jahr</span>
          <select value={draft.salaryPaymentsPerYear} onChange={(e) => update({ salaryPaymentsPerYear: Number(e.target.value) })}>
            <option value={12}>12</option>
            <option value={13}>13 (mit 13. Monatslohn)</option>
            <option value={14}>14</option>
          </select>
        </label>
      </div>
    ),
  },
  {
    title: 'Notgroschen',
    intro: 'Liquidität für Unvorhergesehenes, z. B. auf dem Sparkonto. Gilt nicht als investiert. 0 lassen, wenn keiner vorhanden ist.',
    blocker: (d) => (isSavings(d.emergencyFund) ? undefined : 'Bitte alle Felder ausfüllen (0 ist erlaubt).'),
    Body: ({ draft, update }) => (
      <SavingsFields value={draft.emergencyFund} returnLabel="Zins pro Jahr" onChange={(emergencyFund) => update({ emergencyFund })} />
    ),
  },
  {
    title: 'Säule 3a',
    intro: 'Gebundene Vorsorge. Die erwartete Rendite ist deine eigene Annahme, z. B. je nach Konto oder Wertschriftenlösung.',
    blocker: (d) => {
      if (d.hasPillar3a === undefined) return 'Bitte wählen, ob eine Säule 3a vorhanden ist.';
      return d.hasPillar3a && !isSavings(d.pillar3a) ? 'Bitte alle Felder ausfüllen.' : undefined;
    },
    Body: ({ draft, update }) => (
      <>
        <div className="button-row" role="radiogroup" aria-label="Säule 3a vorhanden?">
          {[true, false].map((value) => (
            <button key={String(value)} type="button" role="radio" aria-checked={draft.hasPillar3a === value}
              className={`button${draft.hasPillar3a === value ? ' button--primary' : ''}`}
              onClick={() => update({ hasPillar3a: value })}>
              {value ? 'Ja, habe ich' : 'Nein'}
            </button>
          ))}
        </div>
        {draft.hasPillar3a && (
          <SavingsFields value={draft.pillar3a} returnLabel="Erwartete Rendite p.a." onChange={(pillar3a) => update({ pillar3a })} />
        )}
      </>
    ),
  },
  {
    title: 'Weitere Anlagen',
    intro: 'Frei verfügbare Anlagen (Säule 3b), z. B. ETF, Aktien oder Krypto. Du kannst auch keine erfassen.',
    blocker: (d) => (d.investments.every(isInvestment) ? undefined : 'Bitte bei jeder Anlage alle Felder ausfüllen oder sie entfernen.'),
    Body: ({ draft, update }) => {
      const setAt = (index: number, value: Optional<InvestmentAnswer>) =>
        update({ investments: draft.investments.map((item, i) => (i === index ? value : item)) });
      return (
        <>
          {draft.investments.map((investment, index) => (
            <fieldset key={index} className="wizard-investment">
              <label className="field">
                <span className="field__label">Name</span>
                <input value={investment.name ?? ''} placeholder="z. B. ETF" maxLength={100}
                  onChange={(e) => setAt(index, { ...investment, name: e.target.value })} />
              </label>
              <SavingsFields value={investment} returnLabel="Erwartete Rendite p.a."
                onChange={(value) => setAt(index, { ...investment, ...value })} />
              <button type="button" className="button button--ghost"
                onClick={() => update({ investments: draft.investments.filter((_, i) => i !== index) })}>
                Entfernen
              </button>
            </fieldset>
          ))}
          <button type="button" className="button"
            onClick={() => update({ investments: [...draft.investments, { name: '', balance: undefined, monthlyContribution: undefined, expectedReturn: undefined }] })}>
            + Anlage hinzufügen
          </button>
        </>
      );
    },
  },
  {
    title: 'Annahmen',
    intro: 'Allgemeine Annahmen für die Pensionsrechnung, mit üblichen Startwerten vorausgefüllt. Du kannst sie später jederzeit ändern.',
    blocker: (d) =>
      isRate(d.withdrawalRate) && isRate(d.inflation) && isAmount(d.statePensionReplacementRate) && isAmount(d.targetReplacementRate)
        ? undefined
        : 'Bitte alle Annahmen ausfüllen.',
    Body: ({ draft, update }) => (
      <div className="wizard-fields">
        <NumberField label="Entnahmerate im Alter" percent value={draft.withdrawalRate} onChange={(v) => update({ withdrawalRate: v })} />
        <NumberField label="Inflation" percent value={draft.inflation} onChange={(v) => update({ inflation: v })} />
        <NumberField label="AHV + PK (vom Lohn)" percent value={draft.statePensionReplacementRate}
          onChange={(v) => update({ statePensionReplacementRate: v })} />
        <NumberField label="Nötige Rente (vom Lohn)" percent value={draft.targetReplacementRate}
          onChange={(v) => update({ targetReplacementRate: v })} />
      </div>
    ),
  },
];

const Summary = ({ plan }: { plan: FinancialPlan }) => {
  const { summary } = evaluatePlan(plan, new Date());
  const { retirementYear, monthlyNetSalary } = plan.assumptions;
  return (
    <>
      <dl className="facts">
        <div><dt>Pensionierung</dt><dd>{retirementYear}</dd></div>
        <div><dt>Nettolohn / Monat</dt><dd>{formatChf(monthlyNetSalary)}</dd></div>
        <div><dt>Vermögen heute</dt><dd>{formatChf(summary.wealth.current)}</dd></div>
        <div><dt>Sparrate / Monat</dt><dd>{formatChf(summary.savings.monthly)} ({formatPercent(summary.savings.rate)})</dd></div>
        <div><dt>Vermögen {retirementYear} (real)</dt><dd>{formatChf(summary.wealth.atRetirementReal)}</dd></div>
        <div><dt>Rente / Monat vs. Bedarf</dt><dd>{formatChf(summary.pension.totalMonthly)} / {formatChf(summary.pension.requiredMonthly)}</dd></div>
      </dl>
      <h3>Anlagen</h3>
      {plan.assets.length === 0 ? (
        <p className="muted">Keine Anlagen erfasst.</p>
      ) : (
        <ul className="wizard-assets">
          {plan.assets.map((a) => (
            <li key={a.id}>
              <strong>{a.name}</strong>: {formatChf(a.balance)}, {formatChf(a.monthlyContribution)} / Monat, {formatPercent(a.expectedReturn)} p.a.
            </li>
          ))}
        </ul>
      )}
      <p className="muted">Beträge in heutigen Franken; Vorschau auf Basis deiner Annahmen.</p>
    </>
  );
};

interface NewClientWizardProps {
  initialName: string;
  onCancel: () => void;
  onFinish: (name: string, plan: FinancialPlan) => void;
}

export const NewClientWizard = ({ initialName, onCancel, onFinish }: NewClientWizardProps) => {
  const currentYear = new Date().getFullYear();
  const [draft, setDraft] = useState(() => initialDraft(initialName));
  const [stepIndex, setStepIndex] = useState(0);
  const update = (changes: Partial<Draft>) => setDraft((d) => ({ ...d, ...changes }));

  const isSummary = stepIndex === STEPS.length;
  const step = STEPS[stepIndex];
  const blocker = step?.blocker(draft, currentYear) ?? (draft.name.trim() === '' ? 'Bitte einen Namen eingeben.' : undefined);
  const answers = isSummary ? toAnswers(draft) : undefined;
  const validation = answers ? validatePlan(planFromWizard(answers, currentYear)) : undefined;

  return (
    <main className="app wizard">
      <header className="header">
        <div className="header__title">
          <button type="button" className="button button--ghost" onClick={onCancel}>← Abbrechen</button>
          <h1>Neuer Mandant</h1>
        </div>
      </header>
      <section className="card wizard-card">
        <p className="wizard-progress">Schritt {stepIndex + 1} von {STEPS.length + 1}</p>
        <div className="wizard-progress-bar" aria-hidden><span style={{ width: `${((stepIndex + 1) / (STEPS.length + 1)) * 100}%` }} /></div>
        <h2>{step ? step.title : 'Übersicht'}</h2>
        <p className="muted">{step ? step.intro : `So sieht der Plan für ${draft.name.trim()} aus. Alles lässt sich danach unter «Eingaben» anpassen.`}</p>

        {step && <step.Body draft={draft} update={update} currentYear={currentYear} />}
        {isSummary && validation?.ok && <Summary plan={validation.plan} />}
        {isSummary && validation && !validation.ok && (
          <p className="banner banner--error">Der Plan ist noch nicht gültig: {validation.issues[0]?.message}</p>
        )}

        <div className="wizard-nav">
          <button type="button" className="button button--ghost" disabled={stepIndex === 0} onClick={() => setStepIndex((i) => i - 1)}>
            Zurück
          </button>
          {blocker && !isSummary && <span className="muted wizard-hint">{blocker}</span>}
          {isSummary ? (
            <button type="button" className="button button--primary" disabled={!validation?.ok}
              onClick={() => validation?.ok && onFinish(draft.name.trim(), validation.plan)}>
              Plan erstellen
            </button>
          ) : (
            <button type="button" className="button button--primary" disabled={blocker !== undefined} onClick={() => setStepIndex((i) => i + 1)}>
              Weiter
            </button>
          )}
        </div>
      </section>
    </main>
  );
};
