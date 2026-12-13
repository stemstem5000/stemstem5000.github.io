import { useState, type FormEvent } from 'react';
import {
  addMeal,
  EFFORT_LABELS,
  EFFORTS,
  FREQUENCIES,
  FREQUENCY_LABELS,
  mealStatuses,
  parseTags,
  removeMeal,
  updateMeal,
  type IsoDate,
  type Meal,
  type MealPlan,
  type MealStatus,
  type ValidationIssue,
} from '../../domain';
import { formatAgo, formatDay } from '../format';

type Edit = (change: (plan: MealPlan) => MealPlan) => void;
type SortOrder = 'list' | 'due' | 'name';

interface MealListProps {
  plan: MealPlan;
  today: IsoDate;
  issues: ValidationIssue[];
  onEdit: Edit;
}

const errorAt = (issues: ValidationIssue[], path: string) => issues.find((i) => i.path === path)?.message;

const statusText = (status: MealStatus | undefined): string => {
  if (!status) return '';
  const parts = [status.daysSince === null ? 'noch nie gegessen' : `zuletzt ${formatAgo(status.daysSince)}`];
  if (status.nextPlanned) parts.push(`geplant ${formatDay(status.nextPlanned)}`);
  return parts.join(' · ');
};

const isDue = (status: MealStatus | undefined) =>
  status !== undefined && status.nextPlanned === null && status.dueRatio !== null && status.dueRatio >= 1;

/** Tags are typed as comma-separated text and only turned into a list when the field is left. */
const TagsField = ({ meal, onEdit }: { meal: Meal; onEdit: Edit }) => {
  const [text, setText] = useState(meal.tags.join(', '));
  return (
    <label className="field">
      <span className="field__label">Stichworte (mit Komma getrennt)</span>
      <input value={text} placeholder="z. B. vegetarisch, Fisch" onChange={(e) => setText(e.target.value)}
        onBlur={() => {
          const tags = parseTags(text);
          setText(tags.join(', '));
          onEdit((p) => updateMeal(p, meal.id, { tags }));
        }} />
      <span className="field__hint">An benachbarten Tagen werden möglichst keine Gerichte mit gleichem Stichwort vorgeschlagen.</span>
    </label>
  );
};

interface MealRowProps {
  plan: MealPlan;
  meal: Meal;
  index: number;
  status: MealStatus | undefined;
  issues: ValidationIssue[];
  expanded: boolean;
  onToggle: () => void;
  onEdit: Edit;
}

const MealRow = ({ plan, meal, index, status, issues, expanded, onToggle, onEdit }: MealRowProps) => {
  const nameError = errorAt(issues, `meals.${index}.name`);
  const update = (changes: Partial<Omit<Meal, 'id'>>) => onEdit((p) => updateMeal(p, meal.id, changes));
  const slots = plan.settings.slots;
  const uses = plan.entries.filter((e) => e.mealId === meal.id).length;

  const remove = () => {
    const message = uses > 0
      ? `«${meal.name}» entfernen? Es steht ${uses}× im Plan (auch im Verlauf); diese Einträge werden ebenfalls entfernt. `
        + 'Tipp: «Im Vorschlag» ausschalten behält den Verlauf.'
      : `«${meal.name}» entfernen?`;
    if (window.confirm(message)) onEdit((p) => removeMeal(p, meal.id));
  };

  const toggleSlot = (slotId: string, on: boolean) => {
    const next = on ? [...meal.slotIds, slotId] : meal.slotIds.filter((s) => s !== slotId);
    update({ slotIds: slots.map((s) => s.id).filter((id) => next.includes(id)) });
  };

  return (
    <li className={`meal${meal.active ? '' : ' meal--paused'}`}>
      <div className="meal__main">
        <label className={`field field--text${nameError ? ' field--invalid' : ''}`}>
          <span className="visually-hidden">Name</span>
          <input value={meal.name} maxLength={100} aria-invalid={Boolean(nameError)} onChange={(e) => update({ name: e.target.value })} />
          {nameError && <span className="field__error">{nameError}</span>}
        </label>
        <label className="field">
          <span className="visually-hidden">Wie oft</span>
          <select value={meal.frequency} onChange={(e) => update({ frequency: e.target.value as Meal['frequency'] })}>
            {FREQUENCIES.map((f) => <option key={f} value={f}>{FREQUENCY_LABELS[f]}</option>)}
          </select>
        </label>
        <label className="field">
          <span className="visually-hidden">Aufwand</span>
          <select value={meal.effort} onChange={(e) => update({ effort: e.target.value as Meal['effort'] })}>
            {EFFORTS.map((f) => <option key={f} value={f}>{EFFORT_LABELS[f]}</option>)}
          </select>
        </label>
        <span className="meal__status">
          {!meal.active && <span className="tag">pausiert</span>}
          {meal.active && isDue(status) && <span className="tag tag--due">fällig</span>}
          {meal.tags.map((t) => <span key={t} className="tag">{t}</span>)}
          <span className="muted">{statusText(status)}</span>
        </span>
        <button type="button" className="button button--ghost button--icon" aria-expanded={expanded}
          aria-label={expanded ? 'Details schliessen' : 'Details'} title="Details" onClick={onToggle}>
          {expanded ? '▴' : '▾'}
        </button>
      </div>

      {expanded && (
        <div className="meal__details">
          <TagsField meal={meal} onEdit={onEdit} />
          <label className="field">
            <span className="field__label">Zuletzt gekocht (vor dem Plan)</span>
            <input type="date" value={meal.lastCooked ?? ''} onChange={(e) => update({ lastCooked: e.target.value || null })} />
            <span className="field__hint">Damit der erste Vorschlag weiss, was länger her ist. Danach zählt der Plan.</span>
          </label>
          {slots.length > 1 && (
            <fieldset className="field checkbox-group">
              <legend className="field__label">Passt zu</legend>
              {slots.map((slot) => (
                <label key={slot.id} className="checkbox">
                  <input type="checkbox" checked={meal.slotIds.length === 0 || meal.slotIds.includes(slot.id)}
                    onChange={(e) => {
                      // An empty list means «every slot»; unticking one makes the list explicit.
                      if (meal.slotIds.length === 0 && !e.target.checked) {
                        update({ slotIds: slots.map((s) => s.id).filter((id) => id !== slot.id) });
                      } else {
                        toggleSlot(slot.id, e.target.checked);
                      }
                    }} />
                  {slot.name}
                </label>
              ))}
            </fieldset>
          )}
          <label className="field field--wide">
            <span className="field__label">Notiz (z. B. Rezept-Link)</span>
            <textarea value={meal.note} maxLength={500} rows={2} onChange={(e) => update({ note: e.target.value })} />
          </label>
          <div className="meal__detail-actions">
            <label className="checkbox">
              <input type="checkbox" checked={meal.active} onChange={(e) => update({ active: e.target.checked })} />
              Im Vorschlag (ausschalten pausiert das Gericht, z. B. ausserhalb der Saison)
            </label>
            {status && status.timesEaten > 0 && <span className="muted">{status.timesEaten}× im Verlauf</span>}
            <button type="button" className="button button--ghost button--danger" onClick={remove}>Entfernen</button>
          </div>
        </div>
      )}
    </li>
  );
};

/** The repertoire: every meal with how often and how much work, plus where it stands. */
export const MealList = ({ plan, today, issues, onEdit }: MealListProps) => {
  const [newName, setNewName] = useState('');
  const [expanded, setExpanded] = useState<Set<string>>(new Set());
  const [order, setOrder] = useState<SortOrder>('list');
  const statuses = mealStatuses(plan, today);

  const add = (event: FormEvent) => {
    event.preventDefault();
    if (newName.trim() === '') return;
    onEdit((p) => addMeal(p, newName.trim()));
    setNewName('');
  };

  const toggle = (id: string) => setExpanded((current) => {
    const next = new Set(current);
    if (next.has(id)) next.delete(id); else next.add(id);
    return next;
  });

  const indexed = plan.meals.map((meal, index) => ({ meal, index }));
  const sorted = order === 'name'
    ? [...indexed].sort((a, b) => a.meal.name.localeCompare(b.meal.name, 'de'))
    : order === 'due'
      ? [...indexed].sort((a, b) => (statuses.get(b.meal.id)?.dueRatio ?? Infinity) - (statuses.get(a.meal.id)?.dueRatio ?? Infinity))
      : indexed;

  return (
    <section className="card">
      <div className="card__head">
        <div>
          <h2>Gerichte</h2>
          <p className="muted">
            Euer Repertoire. «Wie oft» bestimmt, wann ein Gericht wieder vorgeschlagen wird; der Aufwand,
            an welchen Tagen es passt (siehe Einstellungen).
          </p>
        </div>
        {plan.meals.length > 1 && (
          <label className="field sort-field">
            <span className="field__label">Sortieren</span>
            <select value={order} onChange={(e) => setOrder(e.target.value as SortOrder)}>
              <option value="list">wie erfasst</option>
              <option value="due">am längsten her</option>
              <option value="name">Name</option>
            </select>
          </label>
        )}
      </div>

      <form className="add-meal" onSubmit={add}>
        <input value={newName} placeholder="Neues Gericht, z. B. Gemüsesuppe" maxLength={100} aria-label="Neues Gericht"
          onChange={(e) => setNewName(e.target.value)} />
        <button type="submit" className="button button--primary" disabled={newName.trim() === ''}>Hinzufügen</button>
      </form>

      {plan.meals.length === 0 ? (
        <p className="empty">Noch keine Gerichte. Erfasst oben, was ihr regelmässig oder ab und zu kocht.</p>
      ) : (
        <ul className="meals">
          {sorted.map(({ meal, index }) => (
            <MealRow key={meal.id} plan={plan} meal={meal} index={index} status={statuses.get(meal.id)} issues={issues}
              expanded={expanded.has(meal.id)} onToggle={() => toggle(meal.id)} onEdit={onEdit} />
          ))}
        </ul>
      )}
    </section>
  );
};
