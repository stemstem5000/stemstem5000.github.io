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
  title: (draft: Draft) => string;
  intro: (draft: Draft) => ReactNode;
  /** Why the step cannot be finished yet, or undefined if it can. */
  blocker: (draft: Draft, currentYear: number) => string | undefined;
  Body: (props: StepProps) => ReactNode;
}

const firstName = (draft: Draft): string => draft.name.trim().split(/\s+/)[0] ?? '';

interface SavingsHints {
  balance?: string;
  monthlyContribution?: string;
  expectedReturn?: string;
}

const SavingsFields = ({ value, onChange, returnLabel, hints = {} }: {
  value: Optional<SavingsAnswer>;
  onChange: (value: Optional<SavingsAnswer>) => void;
  returnLabel: string;
  hints?: SavingsHints;
}) => (
  <div className="wizard-fields">
    <NumberField label="Stand heute" unit="CHF" hint={hints.balance} value={value.balance}
      onChange={(v) => onChange({ ...value, balance: v })} />
    <NumberField label="Sparen pro Monat" unit="CHF" hint={hints.monthlyContribution} value={value.monthlyContribution}
      onChange={(v) => onChange({ ...value, monthlyContribution: v })} />
    <NumberField label={returnLabel} percent hint={hints.expectedReturn} value={value.expectedReturn}
      onChange={(v) => onChange({ ...value, expectedReturn: v })} />
  </div>
);

const RETURN_HINT = 'Deine eigene Annahme pro Jahr. Höhere erwartete Renditen gehen meist mit stärkeren Schwankungen einher.';

const STEPS: Step[] = [
  {
    title: (d) => (firstName(d) ? `Hallo ${firstName(d)}!` : 'Hallo!'),
    intro: () => (
      <>
        Ich frage dich jetzt Schritt für Schritt alles ab, was es für deine Pensionsplanung braucht – das dauert etwa
        fünf Minuten. Am Schluss siehst du, ob dein Einkommen im Alter reicht. Zuerst: Wann bist du geboren, und wann
        möchtest du in Pension gehen?
      </>
    ),
    blocker: (d, year) => {
      if (d.birthYear === undefined || d.birthYear < 1900 || d.birthYear > year) return 'Bitte gib dein Geburtsjahr ein.';
      if (d.retirementAge === undefined || d.retirementAge < 40 || d.retirementAge > 80) return 'Bitte gib ein Pensionsalter zwischen 40 und 80 ein.';
      if (retirementYearOf({ birthYear: d.birthYear, retirementAge: d.retirementAge }) <= year) return 'Die Pensionierung muss in der Zukunft liegen.';
      return undefined;
    },
    Body: ({ draft, update, currentYear }) => {
      const retirementYear = draft.birthYear !== undefined && draft.retirementAge !== undefined
        ? retirementYearOf({ birthYear: draft.birthYear, retirementAge: draft.retirementAge })
        : undefined;
      return (
        <>
          <label className="field">
            <span className="field__label">Name</span>
            <input value={draft.name} onChange={(e) => update({ name: e.target.value })} maxLength={100} />
            <span className="field__hint">So heisst später auch die Datei mit deinem Plan.</span>
          </label>
          <div className="wizard-fields">
            <NumberField label="Geburtsjahr" value={draft.birthYear} optional onChange={(v) => update({ birthYear: v })} />
            <NumberField label="Pensionsalter" unit="Jahre" value={draft.retirementAge} optional
              onChange={(v) => update({ retirementAge: v })}
              hint="Das ordentliche Rentenalter in der Schweiz ist 65. Gehst du früher, bleibt weniger Zeit zum Sparen und du lebst länger von deinem Vermögen." />
          </div>
          {retirementYear !== undefined && retirementYear > currentYear && (
            <p className="wizard-note">
              Du gehst im Jahr <strong>{retirementYear}</strong> in Pension – bis dahin sind es noch{' '}
              <strong>{retirementYear - currentYear} Jahre</strong>, in denen dein Vermögen wachsen kann.
            </p>
          )}
        </>
      );
    },
  },
  {
    title: () => 'Wie viel verdienst du?',
    intro: () => (
      <>
        Dein Nettolohn ist die Grundlage für vieles: Daraus berechne ich deine Sparquote, schätze deine Renten aus AHV
        und Pensionskasse und wie viel du im Alter zum Leben brauchst.
      </>
    ),
    blocker: (d) => (isAmount(d.monthlyNetSalary) ? undefined : 'Bitte gib deinen Nettolohn pro Monat ein.'),
    Body: ({ draft, update }) => (
      <div className="wizard-fields">
        <NumberField label="Nettolohn pro Monat" unit="CHF" value={draft.monthlyNetSalary} optional
          onChange={(v) => update({ monthlyNetSalary: v })}
          hint="Der Betrag, der jeden Monat auf deinem Konto landet – nach Abzug von AHV, Pensionskasse usw." />
        <label className="field">
          <span className="field__label">Monatslöhne pro Jahr</span>
          <select value={draft.salaryPaymentsPerYear} onChange={(e) => update({ salaryPaymentsPerYear: Number(e.target.value) })}>
            <option value={12}>12</option>
            <option value={13}>13 (mit 13. Monatslohn)</option>
            <option value={14}>14</option>
          </select>
          <span className="field__hint">Bekommst du einen 13. Monatslohn, wähle 13.</span>
        </label>
      </div>
    ),
  },
  {
    title: () => 'Hast du einen Notgroschen?',
    intro: () => (
      <>
        Ein Notgroschen ist deine Reserve für Unvorhergesehenes, etwa eine Reparatur oder eine Lücke im Einkommen. Viele
        halten dafür einige Monatsausgaben auf einem Sparkonto bereit. Er zählt nicht als investiertes Vermögen. Hast du
        keinen, lass einfach überall 0 stehen.
      </>
    ),
    blocker: (d) => (isSavings(d.emergencyFund) ? undefined : 'Bitte fülle alle Felder aus – 0 ist erlaubt.'),
    Body: ({ draft, update }) => (
      <SavingsFields value={draft.emergencyFund} returnLabel="Zins pro Jahr" onChange={(emergencyFund) => update({ emergencyFund })}
        hints={{
          monthlyContribution: 'Falls du den Notgroschen noch aufbaust. Sonst 0.',
          expectedReturn: 'Den aktuellen Zins deines Sparkontos findest du im E-Banking.',
        }} />
    ),
  },
  {
    title: () => 'Zahlst du in die Säule 3a ein?',
    intro: () => (
      <>
        Die Säule 3a ist die private Vorsorge mit Steuervorteil: Einzahlungen kannst du vom steuerbaren Einkommen
        abziehen, dafür ist das Geld bis kurz vor der Pensionierung gebunden.
      </>
    ),
    blocker: (d) => {
      if (d.hasPillar3a === undefined) return 'Bitte wähle, ob du eine Säule 3a hast.';
      return d.hasPillar3a && !isSavings(d.pillar3a) ? 'Bitte fülle alle Felder aus.' : undefined;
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
          <SavingsFields value={draft.pillar3a} returnLabel="Erwartete Rendite p.a." onChange={(pillar3a) => update({ pillar3a })}
            hints={{
              balance: 'Zusammen über alle deine 3a-Konten und -Depots.',
              monthlyContribution: 'Pro Jahr gilt ein Maximalbetrag; den aktuellen Wert kennt deine Bank.',
              expectedReturn: 'Ein 3a-Konto bringt meist nur einen tiefen Zins, eine Wertschriftenlösung je nach Aktienanteil mehr – mit Schwankungen.',
            }} />
        )}
        {draft.hasPillar3a === false && (
          <p className="wizard-note">Kein Problem – du kannst eine Säule 3a später jederzeit unter «Eingaben» ergänzen.</p>
        )}
      </>
    ),
  },
  {
    title: () => 'Was hast du sonst noch angelegt?',
    intro: () => (
      <>
        Hier kommen deine frei verfügbaren Anlagen hin, zum Beispiel ETFs, Aktien, Fonds oder Krypto. Für jede Anlage
        brauche ich den aktuellen Wert, wie viel du monatlich dazukaufst und welche Rendite du erwartest. Hast du nichts
        weiter, geh einfach auf «Weiter».
      </>
    ),
    blocker: (d) => (d.investments.every(isInvestment) ? undefined : 'Bitte fülle bei jeder Anlage alle Felder aus oder entferne sie.'),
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
              <SavingsFields value={investment} returnLabel="Erwartete Rendite p.a." hints={{ expectedReturn: RETURN_HINT }}
                onChange={(value) => setAt(index, { ...investment, ...value })} />
              <button type="button" className="button button--ghost"
                onClick={() => update({ investments: draft.investments.filter((_, i) => i !== index) })}>
                Entfernen
              </button>
            </fieldset>
          ))}
          <button type="button" className="button"
            onClick={() => update({ investments: [...draft.investments, { name: '', balance: undefined, monthlyContribution: undefined, expectedReturn: undefined }] })}>
            + {draft.investments.length === 0 ? 'Anlage hinzufügen' : 'Weitere Anlage hinzufügen'}
          </button>
        </>
      );
    },
  },
  {
    title: () => 'Noch ein paar Annahmen',
    intro: () => (
      <>
        Fast geschafft! Für die Rechnung im Alter brauche ich noch ein paar Annahmen. Ich habe übliche Startwerte
        eingesetzt – passe sie an, wenn du es genauer weisst. Du kannst sie später jederzeit ändern.
      </>
    ),
    blocker: (d) =>
      isRate(d.withdrawalRate) && isRate(d.inflation) && isAmount(d.statePensionReplacementRate) && isAmount(d.targetReplacementRate)
        ? undefined
        : 'Bitte fülle alle Annahmen aus.',
    Body: ({ draft, update }) => (
      <div className="wizard-fields">
        <NumberField label="Entnahmerate im Alter" percent value={draft.withdrawalRate} onChange={(v) => update({ withdrawalRate: v })}
          hint="So viel Prozent deines Vermögens entnimmst du im Alter pro Jahr. 4 % ist eine verbreitete Faustregel." />
        <NumberField label="Inflation" percent value={draft.inflation} onChange={(v) => update({ inflation: v })}
          hint="Damit rechne ich alle Beträge in die Kaufkraft von heute um." />
        <NumberField label="AHV + PK (vom Lohn)" percent value={draft.statePensionReplacementRate}
          onChange={(v) => update({ statePensionReplacementRate: v })}
          hint="Grobe Schätzung deiner Renten aus AHV und Pensionskasse. Genauer wird es mit deinem Pensionskassenausweis und einem AHV-Kontoauszug." />
        <NumberField label="Nötige Rente (vom Lohn)" percent value={draft.targetReplacementRate}
          onChange={(v) => update({ targetReplacementRate: v })}
          hint="Wie viel deines heutigen Lohns du im Alter zum Leben brauchst. Oft rechnet man mit 70–80 %." />
      </div>
    ),
  },
];

const Verdict = ({ plan }: { plan: FinancialPlan }) => {
  const { pension, wealth } = evaluatePlan(plan, new Date()).summary;
  const { retirementYear, targetReplacementRate } = plan.assumptions;
  const difference = Math.abs(pension.surplusMonthly);

  return (
    <div className={`verdict verdict--${pension.gapClosed ? 'good' : 'gap'}`} role="status">
      <p className="verdict__headline">
        <span className={`status-icon status-icon--${pension.gapClosed ? 'good' : 'critical'}`} aria-hidden>
          {pension.gapClosed ? '✓' : '!'}
        </span>
        {pension.gapClosed ? 'Deine Vorsorgelücke ist geschlossen' : 'Es bleibt eine Vorsorgelücke'}
      </p>
      <p>
        Ab {retirementYear} hast du voraussichtlich <strong>{formatChf(pension.totalMonthly)} pro Monat</strong>:{' '}
        {formatChf(pension.ownMonthly)} aus deinem Vermögen und {formatChf(pension.stateMonthly)} aus AHV und
        Pensionskasse. Du brauchst etwa {formatChf(pension.requiredMonthly)} ({formatPercent(targetReplacementRate)} deines
        heutigen Lohns).
      </p>
      {pension.gapClosed ? (
        <p>Das sind rund <strong>{formatChf(difference)} pro Monat mehr</strong> als nötig.</p>
      ) : (
        <p>
          Es fehlen dir rund <strong>{formatChf(difference)} pro Monat</strong>. Um das zu decken, bräuchtest du bei der
          Pensionierung zusätzlich etwa <strong>{formatChf(pension.missingCapitalReal)}</strong> Vermögen (in heutiger
          Kaufkraft) – zum Beispiel
          durch eine höhere Sparrate, eine spätere Pensionierung oder eine andere Anlagestrategie.
        </p>
      )}
      <p className="muted">
        Vermögen bei Pensionierung: {formatChf(wealth.atRetirementReal)} in heutiger Kaufkraft
        ({formatChf(wealth.atRetirementNominal)} nominal).
      </p>
    </div>
  );
};

const Summary = ({ plan }: { plan: FinancialPlan }) => {
  const { summary } = evaluatePlan(plan, new Date());
  const { retirementYear, monthlyNetSalary } = plan.assumptions;
  return (
    <>
      <Verdict plan={plan} />
      <h3>Deine Angaben</h3>
      <dl className="facts">
        <div><dt>Pensionierung</dt><dd>{retirementYear}</dd></div>
        <div><dt>Nettolohn / Monat</dt><dd>{formatChf(monthlyNetSalary)}</dd></div>
        <div><dt>Vermögen heute</dt><dd>{formatChf(summary.wealth.current)}</dd></div>
        <div><dt>Sparrate / Monat</dt><dd>{formatChf(summary.savings.monthly)} ({formatPercent(summary.savings.rate)})</dd></div>
      </dl>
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
      <p className="muted">
        Alle Beträge in heutigen Franken. Das ist eine vereinfachte Modellrechnung auf Basis deiner Annahmen – keine
        Finanzberatung.
      </p>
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
  const blocker = step?.blocker(draft, currentYear) ?? (draft.name.trim() === '' ? 'Bitte gib einen Namen ein.' : undefined);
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
        <h2>{step ? step.title(draft) : 'Dein Plan auf einen Blick'}</h2>
        <p className="wizard-intro">
          {step
            ? step.intro(draft)
            : 'Das ist das Ergebnis aus deinen Angaben. Mit «Plan erstellen» übernimmst du alles; danach kannst du jede Zahl unter «Eingaben» anpassen und den Plan als Datei speichern.'}
        </p>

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
