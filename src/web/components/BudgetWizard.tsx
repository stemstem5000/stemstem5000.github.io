import { useState, type ReactNode } from 'react';
import {
  budgetFromWizard,
  comparePots,
  FIXED_FIELDS,
  LIFESTYLE_FIELDS,
  modelById,
  monthlyIncome,
  POT_INFO,
  recommendModel,
  RESERVE_FIELDS,
  SAVINGS_FIELDS,
  SPLIT_MODELS,
  suggestLifestyle,
  suggestSavings,
  total,
  validateBudget,
  type Budget,
  type FixedKey,
  type LifestyleKey,
  type SavingsKey,
  type SplitModel,
  type WizardAnswers,
  type WizardField,
} from '../../domain';
import { formatChf, formatPercent } from '../format';
import { NumberField } from './NumberField';

/**
 * Guided setup of a new budget: income, fixed costs, a split model with
 * explanations, then suggested amounts for savings and lifestyle that the
 * user can adjust. Empty amount fields count as 0.
 */

type Amounts<K extends string> = Partial<Record<K, number | undefined>>;

interface Draft {
  name: string;
  monthlySalary?: number | undefined;
  salaryPaymentsPerYear: number;
  otherIncome?: number | undefined;
  fixed: Amounts<FixedKey>;
  modelId?: SplitModel['id'] | undefined;
  hasEmergencyFund?: boolean | undefined;
  savings: Amounts<SavingsKey>;
  lifestyle: Amounts<LifestyleKey>;
}

const isAmount = (value: number | undefined): boolean => value === undefined || (Number.isFinite(value) && value >= 0);
const allAmounts = (amounts: Amounts<string>): boolean => Object.values(amounts).every(isAmount);
const filled = <K extends string>(fields: WizardField<K>[], amounts: Amounts<K>): Record<K, number> =>
  Object.fromEntries(fields.map((f) => [f.key, amounts[f.key] ?? 0])) as Record<K, number>;
const isEmpty = (amounts: Amounts<string>): boolean => Object.values(amounts).every((v) => v === undefined);

const incomeOf = (d: Draft): number =>
  monthlyIncome({ monthlySalary: d.monthlySalary ?? 0, salaryPaymentsPerYear: d.salaryPaymentsPerYear, otherIncome: d.otherIncome ?? 0 });
const fixedOf = (d: Draft) => filled(FIXED_FIELDS, d.fixed);
const savingsOf = (d: Draft) => filled(SAVINGS_FIELDS, d.savings);
const lifestyleOf = (d: Draft) => filled([...RESERVE_FIELDS, ...LIFESTYLE_FIELDS], d.lifestyle);
const fixedShareOf = (d: Draft): number => (incomeOf(d) > 0 ? total(fixedOf(d)) / incomeOf(d) : 0);
const remainingFor = (d: Draft): number => incomeOf(d) - total(fixedOf(d)) - total(savingsOf(d));

const toAnswers = (d: Draft): WizardAnswers => ({
  monthlySalary: d.monthlySalary ?? 0,
  salaryPaymentsPerYear: d.salaryPaymentsPerYear,
  otherIncome: d.otherIncome ?? 0,
  fixed: fixedOf(d),
  modelId: d.modelId ?? 'classic',
  savings: savingsOf(d),
  lifestyle: lifestyleOf(d),
});

interface StepProps {
  draft: Draft;
  update: (changes: Partial<Draft>) => void;
}

interface Step {
  title: string;
  intro: (draft: Draft) => ReactNode;
  /** Why the step cannot be finished yet, or undefined if it can. */
  blocker: (draft: Draft) => string | undefined;
  /** Changes applied when the step is entered (e.g. suggestions). */
  prepare?: (draft: Draft) => Partial<Draft>;
  Body: (props: StepProps) => ReactNode;
}

const AmountFields = <K extends string>({ fields, amounts, onChange }: {
  fields: WizardField<K>[];
  amounts: Amounts<K>;
  onChange: (amounts: Amounts<K>) => void;
}) => (
  <div className="wizard-fields">
    {fields.map((f) => (
      <NumberField key={f.key} label={f.label} unit="CHF" optional hint={f.hint} value={amounts[f.key]}
        onChange={(v) => onChange({ ...amounts, [f.key]: v })} />
    ))}
  </div>
);

/** A live line comparing an amount with a target. */
const Gauge = ({ label, amount, target }: { label: string; amount: number; target: number }) => {
  const diff = target - amount;
  return (
    <p className={`wizard-note${diff < 0 ? ' wizard-note--warn' : ''}`}>
      {label}: <strong>{formatChf(amount)}</strong> von {formatChf(target)}
      {diff === 0 ? ' – genau aufgeteilt.' : diff > 0 ? ` – noch ${formatChf(diff)} frei.` : ` – ${formatChf(-diff)} mehr als vorgesehen.`}
    </p>
  );
};

const PotBar = ({ shares }: { shares: SplitModel['shares'] }) => (
  <div className="pot-bar" aria-hidden>
    {(['needs', 'wants', 'savings'] as const).map((pot) => (
      <span key={pot} className={`pot-bar__part pot--${pot}`} style={{ width: `${shares[pot] * 100}%` }}>
        {Math.round(shares[pot] * 100)}
      </span>
    ))}
  </div>
);

const STEPS: Step[] = [
  {
    title: 'Hallo! Wie viel kommt jeden Monat rein?',
    intro: () => (
      <>
        Ich helfe dir, dein Einkommen sinnvoll aufzuteilen – das dauert etwa fünf Minuten. Du gibst an, was du verdienst
        und was fix weggeht; für den Rest mache ich dir Vorschläge, die du anpassen kannst. Alle Beträge sind pro Monat.
      </>
    ),
    blocker: (d) => {
      if (d.name.trim() === '') return 'Bitte gib deinem Budget einen Namen.';
      if (d.monthlySalary === undefined || !isAmount(d.monthlySalary) || d.monthlySalary === 0) return 'Bitte gib deinen Nettolohn pro Monat ein.';
      return isAmount(d.otherIncome) ? undefined : 'Bitte prüfe die weiteren Einnahmen.';
    },
    Body: ({ draft, update }) => (
      <>
        <label className="field">
          <span className="field__label">Name des Budgets</span>
          <input value={draft.name} onChange={(e) => update({ name: e.target.value })} maxLength={100} placeholder="z. B. Budget 2027" />
          <span className="field__hint">So heisst später auch die Datei.</span>
        </label>
        <div className="wizard-fields">
          <NumberField label="Nettolohn pro Monat" unit="CHF" optional value={draft.monthlySalary}
            onChange={(v) => update({ monthlySalary: v })}
            hint="Der Betrag, der auf deinem Konto landet – nach Abzug von AHV, Pensionskasse usw." />
          <label className="field">
            <span className="field__label">Monatslöhne pro Jahr</span>
            <select value={draft.salaryPaymentsPerYear} onChange={(e) => update({ salaryPaymentsPerYear: Number(e.target.value) })}>
              <option value={12}>12</option>
              <option value={13}>13 (mit 13. Monatslohn)</option>
              <option value={14}>14</option>
            </select>
            <span className="field__hint">Einen 13. Monatslohn verteile ich auf 12 Monate. So hast du jeden Monat gleich viel und musst nicht auf den Dezember warten.</span>
          </label>
          <NumberField label="Weitere Einnahmen" unit="CHF" optional value={draft.otherIncome}
            onChange={(v) => update({ otherIncome: v })} hint="Z. B. Nebenjob oder Kinderzulagen. Sonst leer lassen." />
        </div>
        {(draft.monthlySalary ?? 0) > 0 && (
          <p className="wizard-note">Du hast jeden Monat <strong>{formatChf(incomeOf(draft))}</strong> zur Verfügung.</p>
        )}
      </>
    ),
  },
  {
    title: 'Was geht fix weg?',
    intro: () => (
      <>
        Fixkosten sind Ausgaben, die jeden Monat anfallen und die du kurzfristig kaum ändern kannst. Trag ein, was du
        weisst – leere Felder zählen als 0. Bei jährlichen Rechnungen nimmst du den Jahresbetrag geteilt durch 12.
      </>
    ),
    blocker: (d) => (allAmounts(d.fixed) ? undefined : 'Bitte prüfe die Beträge – negative Zahlen gehen nicht.'),
    Body: ({ draft, update }) => (
      <>
        <AmountFields fields={FIXED_FIELDS} amounts={draft.fixed} onChange={(fixed) => update({ fixed })} />
        <p className="wizard-note">
          Fixkosten: <strong>{formatChf(total(fixedOf(draft)))}</strong>, das sind{' '}
          <strong>{formatPercent(fixedShareOf(draft))}</strong> deines Einkommens.
        </p>
      </>
    ),
  },
  {
    title: 'Wie möchtest du aufteilen?',
    intro: () => (
      <>
        Eine bewährte Methode ist, das Einkommen in drei Töpfe aufzuteilen. Jeder Franken bekommt so eine Aufgabe, und du
        siehst auf einen Blick, ob das Verhältnis stimmt. Die Prozente sind Richtwerte, keine starren Regeln.
      </>
    ),
    prepare: (d) => (d.modelId ? {} : { modelId: recommendModel(fixedShareOf(d)) }),
    blocker: (d) => (d.modelId ? undefined : 'Bitte wähle eine Aufteilung.'),
    Body: ({ draft, update }) => {
      const income = incomeOf(draft);
      const recommended = recommendModel(fixedShareOf(draft));
      return (
        <>
          <dl className="pot-legend">
            {(['needs', 'wants', 'savings'] as const).map((pot) => (
              <div key={pot}>
                <dt><span className={`legend__swatch pot--${pot}`} aria-hidden /> {POT_INFO[pot].name}</dt>
                <dd>{POT_INFO[pot].explanation}</dd>
              </div>
            ))}
          </dl>
          <div className="models" role="radiogroup" aria-label="Aufteilung">
            {SPLIT_MODELS.map((m) => (
              <button key={m.id} type="button" role="radio" aria-checked={draft.modelId === m.id}
                className={`model${draft.modelId === m.id ? ' model--active' : ''}`} onClick={() => update({ modelId: m.id })}>
                <span className="model__head">
                  <strong>{m.name}</strong>
                  {m.id === recommended && <span className="tag tag--recommended">Empfohlen für dich</span>}
                </span>
                <PotBar shares={m.shares} />
                <span className="model__amounts">
                  {formatChf(income * m.shares.needs)} · {formatChf(income * m.shares.wants)} · {formatChf(income * m.shares.savings)}
                </span>
                <span className="model__text">{m.summary}</span>
                <span className="model__text muted">{m.suitedFor}</span>
              </button>
            ))}
          </div>
          <p className="wizard-note">
            {fixedShareOf(draft) === 0
              ? 'Du hast noch keine Fixkosten eingetragen. Der Klassiker ist ein guter Startpunkt – du kannst die Aufteilung später jederzeit anpassen.'
              : recommended === 'highFixed'
              ? `Deine Fixkosten machen ${formatPercent(fixedShareOf(draft))} aus – mehr als die Hälfte. Darum empfehle ich dir die Variante mit mehr Platz für Fixkosten.`
              : `Deine Fixkosten machen ${formatPercent(fixedShareOf(draft))} aus und passen damit gut in den Klassiker.`}
          </p>
        </>
      );
    },
  },
  {
    title: 'Sparen & Vorsorge',
    intro: (d) => {
      const model = modelById(d.modelId ?? 'classic');
      return (
        <>
          Bei deiner Aufteilung sind <strong>{formatPercent(model.shares.savings)}</strong>, also{' '}
          <strong>{formatChf(incomeOf(d) * model.shares.savings)}</strong> pro Monat, für deine Zukunft vorgesehen. Tipp:
          Richte einen Dauerauftrag ein, der am Zahltag ausgeführt wird – «zuerst dich selbst bezahlen».
        </>
      );
    },
    blocker: (d) => {
      if (d.hasEmergencyFund === undefined) return 'Bitte sag mir, ob du schon einen Notgroschen hast.';
      return allAmounts(d.savings) ? undefined : 'Bitte prüfe die Beträge.';
    },
    Body: ({ draft, update }) => {
      const model = modelById(draft.modelId ?? 'classic');
      const choose = (hasEmergencyFund: boolean) =>
        update({ hasEmergencyFund, savings: suggestSavings(model, incomeOf(draft), hasEmergencyFund) });
      return (
        <>
          <p className="wizard-question">Hast du schon einen Notgroschen von 3–6 Monatsausgaben?</p>
          <div className="button-row" role="radiogroup" aria-label="Notgroschen vorhanden?">
            {[true, false].map((value) => (
              <button key={String(value)} type="button" role="radio" aria-checked={draft.hasEmergencyFund === value}
                className={`button${draft.hasEmergencyFund === value ? ' button--primary' : ''}`} onClick={() => choose(value)}>
                {value ? 'Ja, habe ich' : 'Nein, noch nicht'}
              </button>
            ))}
          </div>
          {draft.hasEmergencyFund !== undefined && (
            <>
              <p className="wizard-note">
                {draft.hasEmergencyFund
                  ? 'Sehr gut! Dann kann dein Sparbetrag ganz in Vorsorge und Anlagen fliessen.'
                  : 'Dann baust du ihn zuerst auf: Die Hälfte deines Sparbetrags geht in den Notgroschen, bis er voll ist. Danach verschiebst du diesen Betrag ins Anlegen.'}
                {' '}Das ist mein Vorschlag – passe die Beträge an, wie es für dich stimmt.
              </p>
              <AmountFields fields={SAVINGS_FIELDS} amounts={draft.savings} onChange={(savings) => update({ savings })} />
              <Gauge label="Sparen" amount={total(savingsOf(draft))} target={Math.round(incomeOf(draft) * model.shares.savings)} />
            </>
          )}
        </>
      );
    },
  },
  {
    title: 'Rückstellungen & Freizeit',
    intro: (d) => (
      <>
        Nach Fixkosten und Sparen bleiben dir <strong>{formatChf(remainingFor(d))}</strong>. Einen Teil davon legst du
        als <strong>Rückstellungen</strong> zurück: Geld für Ausgaben, die nicht jeden Monat kommen – Ferien, Kleider,
        Geschenke, Zahnarzt. Wer dafür monatlich einen fixen Betrag auf ein separates Konto überweist, wird von grossen
        Rechnungen nicht überrascht. Der Rest ist für Freizeit und Genuss.
      </>
    ),
    prepare: (d) => (isEmpty(d.lifestyle) ? { lifestyle: suggestLifestyle(remainingFor(d)) } : {}),
    blocker: (d) => (allAmounts(d.lifestyle) ? undefined : 'Bitte prüfe die Beträge.'),
    Body: ({ draft, update }) => {
      const remaining = remainingFor(draft);
      return (
        <>
          <h3 className="wizard-subtitle">Rückstellungen</h3>
          <AmountFields fields={RESERVE_FIELDS} amounts={draft.lifestyle} onChange={(lifestyle) => update({ lifestyle })} />
          <h3 className="wizard-subtitle">Freizeit & Lebensstil</h3>
          <AmountFields fields={LIFESTYLE_FIELDS} amounts={draft.lifestyle} onChange={(lifestyle) => update({ lifestyle })} />
          <Gauge label="Verteilt" amount={total(lifestyleOf(draft))} target={Math.max(0, remaining)} />
          <button type="button" className="button button--ghost button--add" onClick={() => update({ lifestyle: suggestLifestyle(remaining) })}>
            Vorschlag neu berechnen
          </button>
        </>
      );
    },
  },
];

const Summary = ({ answers, budget }: { answers: WizardAnswers; budget: Budget }) => {
  const income = monthlyIncome(answers);
  const pots = comparePots(answers);
  const rest = income - pots.reduce((t, p) => t + p.actual, 0);
  const savings = pots.find((p) => p.pot === 'savings')!;
  const model = modelById(answers.modelId);

  return (
    <>
      <div className={`verdict verdict--${rest >= 0 ? 'good' : 'gap'}`} role="status">
        <p className="verdict__headline">
          <span className={`status-icon status-icon--${rest >= 0 ? 'good' : 'critical'}`} aria-hidden>{rest >= 0 ? '✓' : '!'}</span>
          {rest >= 0 ? 'Dein Budget geht auf' : 'Dein Budget geht nicht auf'}
        </p>
        <p>
          {rest > 0 && <>Von {formatChf(income)} sind {formatChf(income - rest)} verteilt; {formatChf(rest)} sind noch frei.</>}
          {rest === 0 && <>Jeder Franken deiner {formatChf(income)} hat eine Aufgabe.</>}
          {rest < 0 && <>Du verteilst {formatChf(-rest)} mehr, als du einnimmst. Kürze am besten bei Freizeit oder Rückstellungen.</>}
          {' '}Du sparst <strong>{formatPercent(savings.actualShare)}</strong> deines Einkommens
          {savings.actualShare + 0.005 >= savings.targetShare ? ' – wie vorgesehen.' : ` – vorgesehen waren ${formatPercent(savings.targetShare)}.`}
        </p>
      </div>
      <h3>Deine Aufteilung im Vergleich zu «{model.name}»</h3>
      <ul className="pots">
        {pots.map((p) => (
          <li key={p.pot} className="pot">
            <span className="pot__name"><span className={`legend__swatch pot--${p.pot}`} aria-hidden /> {POT_INFO[p.pot].name}</span>
            <span className="pot__value">{formatChf(p.actual)} · {formatPercent(p.actualShare)}</span>
            <span className="pot__track">
              <span className={`pot__fill pot--${p.pot}`} style={{ width: `${Math.min(100, p.actualShare * 100)}%` }} />
              <span className="pot__target" style={{ left: `${p.targetShare * 100}%` }} title={`Richtwert ${formatPercent(p.targetShare)}`} />
            </span>
            <span className="pot__detail muted">Richtwert {formatPercent(p.targetShare)} = {formatChf(p.target)}</span>
          </li>
        ))}
      </ul>
      <h3>Deine Kategorien</h3>
      <ul className="wizard-assets">
        {budget.categories.map((c) => (
          <li key={c.id}>
            <strong>{c.name}</strong>: {formatChf(c.items.reduce((t, i) => t + i.amount, 0))} – {c.items.map((i) => i.name).join(', ')}
          </li>
        ))}
      </ul>
      <p className="muted">Die Aufteilungen sind Faustregeln als Orientierung – keine Finanzberatung.</p>
    </>
  );
};

interface BudgetWizardProps {
  initialName: string;
  onCancel: () => void;
  onFinish: (name: string, budget: Budget) => void;
}

export const BudgetWizard = ({ initialName, onCancel, onFinish }: BudgetWizardProps) => {
  const [draft, setDraft] = useState<Draft>({ name: initialName, salaryPaymentsPerYear: 12, fixed: {}, savings: {}, lifestyle: {} });
  const [stepIndex, setStepIndex] = useState(0);
  const update = (changes: Partial<Draft>) => setDraft((d) => ({ ...d, ...changes }));

  const isSummary = stepIndex === STEPS.length;
  const step = STEPS[stepIndex];
  const blocker = step?.blocker(draft);
  const answers = isSummary ? toAnswers(draft) : undefined;
  const budget = answers ? budgetFromWizard(answers) : undefined;
  const validation = budget ? validateBudget(budget) : undefined;

  const goTo = (index: number) => {
    const next = STEPS[index];
    if (next?.prepare) update(next.prepare(draft));
    setStepIndex(index);
    window.scrollTo({ top: 0 });
  };

  return (
    <main className="app wizard">
      <header className="header">
        <div className="header__title">
          <button type="button" className="button button--ghost" onClick={onCancel}>← Abbrechen</button>
          <h1>Neues Budget</h1>
        </div>
      </header>
      <section className="card wizard-card">
        <p className="wizard-progress">Schritt {stepIndex + 1} von {STEPS.length + 1}</p>
        <div className="wizard-progress-bar" aria-hidden><span style={{ width: `${((stepIndex + 1) / (STEPS.length + 1)) * 100}%` }} /></div>
        <h2>{step ? step.title : 'Dein Budget auf einen Blick'}</h2>
        <p className="wizard-intro">
          {step
            ? step.intro(draft)
            : 'Mit «Budget erstellen» übernimmst du alles. Danach kannst du jeden Betrag unter «Eingaben» anpassen, Positionen ergänzen und das Budget als Datei speichern.'}
        </p>

        {step && <step.Body draft={draft} update={update} />}
        {isSummary && answers && validation?.ok && <Summary answers={answers} budget={validation.budget} />}
        {isSummary && validation && !validation.ok && (
          <p className="banner banner--error">Das Budget ist noch nicht gültig: {validation.issues[0]?.message}</p>
        )}

        <div className="wizard-nav">
          <button type="button" className="button button--ghost" disabled={stepIndex === 0} onClick={() => goTo(stepIndex - 1)}>
            Zurück
          </button>
          {blocker && <span className="muted wizard-hint">{blocker}</span>}
          {isSummary ? (
            <button type="button" className="button button--primary" disabled={!validation?.ok}
              onClick={() => validation?.ok && onFinish(draft.name.trim(), validation.budget)}>
              Budget erstellen
            </button>
          ) : (
            <button type="button" className="button button--primary" disabled={blocker !== undefined} onClick={() => goTo(stepIndex + 1)}>
              Weiter
            </button>
          )}
        </div>
      </section>
    </main>
  );
};
