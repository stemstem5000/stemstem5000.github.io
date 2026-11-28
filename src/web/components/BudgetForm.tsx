import type { Budget, BudgetSummary, Category, ValidationIssue } from '../../domain';
import {
  addCategory,
  addIncome,
  addItem,
  moveCategory,
  moveItem,
  removeCategory,
  removeIncome,
  removeItem,
  updateCategory,
  updateIncome,
  updateItem,
} from '../../domain';
import { formatChf, formatPercent } from '../format';
import { categoryColor } from './colors';
import { NumberField } from './NumberField';

type Edit = (change: (budget: Budget) => Budget) => void;

interface BudgetFormProps {
  budget: Budget;
  summary: BudgetSummary;
  issues: ValidationIssue[];
  onEdit: Edit;
}

const errorAt = (issues: ValidationIssue[], path: string) => issues.find((i) => i.path === path)?.message;

const TextField = ({ label, value, error, onChange, compact = false }: { label: string; value: string; error?: string | undefined; onChange: (v: string) => void; compact?: boolean }) => (
  <label className={`field field--text${error ? ' field--invalid' : ''}`}>
    <span className={compact ? 'visually-hidden' : 'field__label'}>{label}</span>
    <input value={value} maxLength={100} onChange={(e) => onChange(e.target.value)} aria-invalid={Boolean(error)} />
    {error && <span className="field__error">{error}</span>}
  </label>
);

const IconButton = ({ label, onClick, disabled, children }: { label: string; onClick: () => void; disabled?: boolean; children: string }) => (
  <button type="button" className="button button--ghost button--icon" aria-label={label} title={label} disabled={disabled} onClick={onClick}>
    {children}
  </button>
);

const IncomeSection = ({ budget, issues, onEdit }: BudgetFormProps) => (
  <div className="rows">
    {budget.incomes.map((income, index) => {
      const err = (field: string) => errorAt(issues, `incomes.${index}.${field}`);
      return (
        <div key={income.id} className="row">
          <TextField label="Bezeichnung" value={income.name} error={err('name')}
            onChange={(name) => onEdit((b) => updateIncome(b, income.id, { name }))} />
          <NumberField label="Betrag / Monat" unit="CHF" value={income.amount} error={err('amount')}
            onChange={(v) => onEdit((b) => updateIncome(b, income.id, { amount: v ?? Number.NaN }))} />
          <IconButton label={`${income.name} entfernen`} onClick={() => onEdit((b) => removeIncome(b, income.id))}>✕</IconButton>
        </div>
      );
    })}
    <button type="button" className="button" onClick={() => onEdit(addIncome)}>+ Einkommen hinzufügen</button>
  </div>
);

interface CategoryCardProps {
  category: Category;
  index: number;
  count: number;
  summary: BudgetSummary;
  issues: ValidationIssue[];
  onEdit: Edit;
}

const CategoryCard = ({ category, index, count, summary, issues, onEdit }: CategoryCardProps) => {
  const err = (field: string) => errorAt(issues, `categories.${index}.${field}`);
  const total = summary.categories.find((c) => c.id === category.id);
  const hasItems = category.items.length > 0;

  const remove = () => {
    if (hasItems && !window.confirm(`Kategorie «${category.name}» mit ${category.items.length} Positionen entfernen?`)) return;
    onEdit((b) => removeCategory(b, category.id));
  };

  return (
    <fieldset className="category" style={{ borderLeftColor: categoryColor(index) }}>
      <div className="category__head">
        <TextField label="Kategorie" value={category.name} error={err('name')}
          onChange={(name) => onEdit((b) => updateCategory(b, category.id, { name }))} />
        {hasItems ? (
          <div className="field">
            <span className="field__label">Total / Monat</span>
            <span className="category__total">
              {formatChf(total?.total ?? 0)}
              <span className="muted"> · {formatPercent(total?.shareOfIncome ?? 0)}</span>
            </span>
          </div>
        ) : (
          <NumberField label="Betrag / Monat" unit="CHF" value={category.amount} error={err('amount')}
            onChange={(v) => onEdit((b) => updateCategory(b, category.id, { amount: v ?? Number.NaN }))} />
        )}
        <div className="category__actions">
          <IconButton label="Nach oben" disabled={index === 0} onClick={() => onEdit((b) => moveCategory(b, category.id, -1))}>↑</IconButton>
          <IconButton label="Nach unten" disabled={index === count - 1} onClick={() => onEdit((b) => moveCategory(b, category.id, 1))}>↓</IconButton>
          <IconButton label={`${category.name} entfernen`} onClick={remove}>✕</IconButton>
        </div>
      </div>

      {hasItems && (
        <div className="rows rows--items">
          {category.items.map((item, i) => {
            const itemErr = (field: string) => errorAt(issues, `categories.${index}.items.${i}.${field}`);
            return (
              <div key={item.id} className="row">
                <TextField compact label="Position" value={item.name} error={itemErr('name')}
                  onChange={(name) => onEdit((b) => updateItem(b, category.id, item.id, { name }))} />
                <NumberField compact label={`${item.name} Betrag`} unit="CHF" value={item.amount} error={itemErr('amount')}
                  onChange={(v) => onEdit((b) => updateItem(b, category.id, item.id, { amount: v ?? Number.NaN }))} />
                <div className="category__actions">
                  <IconButton label="Nach oben" disabled={i === 0} onClick={() => onEdit((b) => moveItem(b, category.id, item.id, -1))}>↑</IconButton>
                  <IconButton label="Nach unten" disabled={i === category.items.length - 1} onClick={() => onEdit((b) => moveItem(b, category.id, item.id, 1))}>↓</IconButton>
                  <IconButton label={`${item.name} entfernen`} onClick={() => onEdit((b) => removeItem(b, category.id, item.id))}>✕</IconButton>
                </div>
              </div>
            );
          })}
        </div>
      )}
      <button type="button" className="button button--ghost button--add" onClick={() => onEdit((b) => addItem(b, category.id))}>
        {hasItems ? '+ Position' : '+ In Positionen aufteilen'}
      </button>
    </fieldset>
  );
};

export const BudgetForm = (props: BudgetFormProps) => {
  const { budget, onEdit } = props;
  return (
    <section className="card">
      <h2>Eingaben</h2>
      <p className="muted">Alle Beträge pro Monat. Eine Kategorie hat entweder einen eigenen Betrag oder setzt sich aus Positionen zusammen.</p>
      <h3>Einkommen</h3>
      <IncomeSection {...props} />
      <h3>Ausgaben &amp; Sparen</h3>
      <div className="categories">
        {budget.categories.map((category, index) => (
          <CategoryCard key={category.id} category={category} index={index} count={budget.categories.length}
            summary={props.summary} issues={props.issues} onEdit={onEdit} />
        ))}
        <button type="button" className="button" onClick={() => onEdit(addCategory)}>+ Kategorie hinzufügen</button>
      </div>
    </section>
  );
};
