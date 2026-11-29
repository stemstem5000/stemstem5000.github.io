import type { Assumptions, FinancialPlan, ValidationIssue } from '../../domain';
import {
  addAsset,
  addPastYear,
  closeYear,
  nextPastYear,
  removeAsset,
  removeSnapshot,
  setSnapshotBalance,
  setSnapshotContribution,
  updateAsset,
  updateAssumption,
} from '../../domain';
import { NumberField } from './NumberField';

type Edit = (change: (plan: FinancialPlan) => FinancialPlan) => void;

interface PlanFormProps {
  plan: FinancialPlan;
  issues: ValidationIssue[];
  onEdit: Edit;
}

const errorAt = (issues: ValidationIssue[], path: string) => issues.find((i) => i.path === path)?.message;

interface AssumptionField {
  key: keyof Assumptions;
  label: string;
  unit?: string;
  percent?: boolean;
}

const ASSUMPTION_GROUPS: { title: string; fields: AssumptionField[] }[] = [
  {
    title: 'Zeitraum & Reserve',
    fields: [
      { key: 'currentYear', label: 'Aktuelles Jahr' },
      { key: 'retirementYear', label: 'Pensionierungsjahr' },
      { key: 'emergencyFund', label: 'Notgroschen', unit: 'CHF' },
    ],
  },
  {
    title: 'Einkommen',
    fields: [
      { key: 'monthlyNetSalary', label: 'Lohn netto / Monat', unit: 'CHF' },
      { key: 'salaryPaymentsPerYear', label: 'Monatslöhne pro Jahr' },
    ],
  },
  {
    title: 'Pension',
    fields: [
      { key: 'withdrawalRate', label: 'Entnahmerate', percent: true },
      { key: 'inflation', label: 'Inflation', percent: true },
      { key: 'statePensionReplacementRate', label: 'AHV + PK (vom Lohn)', percent: true },
      { key: 'targetReplacementRate', label: 'Nötige Rente (vom Lohn)', percent: true },
    ],
  },
];

const AssumptionsSection = ({ plan, issues, onEdit }: PlanFormProps) => (
  <div className="form-groups">
    {ASSUMPTION_GROUPS.map((group) => (
      <fieldset key={group.title} className="form-group">
        <legend>{group.title}</legend>
        {group.fields.map((field) => (
          <NumberField
            key={field.key}
            label={field.label}
            unit={field.unit}
            percent={field.percent}
            value={plan.assumptions[field.key]}
            error={errorAt(issues, `assumptions.${field.key}`)}
            onChange={(value) => onEdit((p) => updateAssumption(p, field.key, value ?? Number.NaN))}
          />
        ))}
      </fieldset>
    ))}
  </div>
);

const AssetsSection = ({ plan, issues, onEdit }: PlanFormProps) => (
  <div className="asset-list">
    {plan.assets.map((asset, index) => {
      const err = (field: string) => errorAt(issues, `assets.${index}.${field}`);
      return (
        <fieldset key={asset.id} className="asset-row">
          <label className={`field${err('name') ? ' field--invalid' : ''}`}>
            <span className="field__label">Name</span>
            <input value={asset.name} onChange={(e) => onEdit((p) => updateAsset(p, asset.id, { name: e.target.value }))} />
          </label>
          <label className="field">
            <span className="field__label">Kategorie</span>
            <select
              value={asset.category}
              onChange={(e) => onEdit((p) => updateAsset(p, asset.id, { category: e.target.value as 'pillar3a' | 'free' }))}
            >
              <option value="pillar3a">Säule 3a</option>
              <option value="free">Frei (3b)</option>
            </select>
          </label>
          <NumberField label="Stand heute" unit="CHF" value={asset.balance} error={err('balance')}
            onChange={(v) => onEdit((p) => updateAsset(p, asset.id, { balance: v ?? Number.NaN }))} />
          <NumberField label="Sparen / Monat" unit="CHF" value={asset.monthlyContribution} error={err('monthlyContribution')}
            onChange={(v) => onEdit((p) => updateAsset(p, asset.id, { monthlyContribution: v ?? Number.NaN }))} />
          <NumberField label="Rendite p.a." percent value={asset.expectedReturn} error={err('expectedReturn')}
            onChange={(v) => onEdit((p) => updateAsset(p, asset.id, { expectedReturn: v ?? Number.NaN }))} />
          <NumberField label="Kurs (optional)" unit="CHF" optional value={asset.unitPrice} error={err('unitPrice')}
            onChange={(v) => onEdit((p) => updateAsset(p, asset.id, { unitPrice: v }))} />
          <button type="button" className="button button--ghost"
            onClick={() => onEdit((p) => removeAsset(p, asset.id))} aria-label={`${asset.name} entfernen`}>
            Entfernen
          </button>
        </fieldset>
      );
    })}
    <button type="button" className="button" onClick={() => onEdit(addAsset)}>+ Anlage hinzufügen</button>
  </div>
);

const HistorySection = ({ plan, issues, onEdit }: PlanFormProps) => (
  <div>
    <p className="muted">
      Tatsächliche Werte vergangener Jahre: Stand am Jahresende und im Jahr eingezahlter Betrag
      (Entnahmen negativ). Daraus berechnet der Reiter «Rendite» die erzielte Rendite.
      «Jahr abschliessen» übernimmt die aktuellen Stände und die geplanten Sparraten für{' '}
      {plan.assumptions.currentYear} und wechselt ins Folgejahr. Frühere Jahre fügst du
      mit «Jahr {nextPastYear(plan)} hinzufügen» nachträglich ein.
    </p>
    <div className="table-scroll">
      <table className="table history-table">
        <thead>
          <tr>
            <th>Jahr</th>
            {plan.assets.map((a) => <th key={a.id}>{a.name}</th>)}
            <th />
          </tr>
        </thead>
        <tbody>
          {plan.history.map((snapshot, index) => (
            <tr key={snapshot.year}>
              <td className="history-table__year">{snapshot.year}</td>
              {plan.assets.map((asset) => (
                <td key={asset.id} data-label={asset.name}>
                  <div className="history-cell">
                    <NumberField label="Stand Ende Jahr" unit="CHF"
                      value={snapshot.balances[asset.id] ?? 0}
                      error={errorAt(issues, `history.${index}.balances.${asset.id}`)}
                      onChange={(v) => onEdit((p) => setSnapshotBalance(p, snapshot.year, asset.id, v ?? Number.NaN))} />
                    <NumberField label="Eingezahlt" unit="CHF"
                      value={snapshot.contributions[asset.id] ?? 0}
                      error={errorAt(issues, `history.${index}.contributions.${asset.id}`)}
                      onChange={(v) => onEdit((p) => setSnapshotContribution(p, snapshot.year, asset.id, v ?? Number.NaN))} />
                  </div>
                </td>
              ))}
              <td className="history-table__actions">
                <button type="button" className="button button--ghost" onClick={() => onEdit((p) => removeSnapshot(p, snapshot.year))}>
                  Entfernen
                </button>
              </td>
            </tr>
          ))}
        </tbody>
      </table>
    </div>
    <div className="button-row">
      <button type="button" className="button" onClick={() => onEdit(addPastYear)}>
        + Jahr {nextPastYear(plan)} hinzufügen
      </button>
      <button type="button" className="button" onClick={() => onEdit(closeYear)}>
        Jahr {plan.assumptions.currentYear} abschliessen
      </button>
    </div>
  </div>
);

export const PlanForm = (props: PlanFormProps) => (
  <section className="card">
    <h2>Eingaben</h2>
    <h3>Annahmen</h3>
    <AssumptionsSection {...props} />
    <h3>Anlagen</h3>
    <AssetsSection {...props} />
    <h3>Historie</h3>
    <HistorySection {...props} />
  </section>
);
