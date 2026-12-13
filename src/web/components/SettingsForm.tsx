import {
  addSlot,
  EFFORTS,
  MAX_EFFORT_LABELS,
  MAX_HORIZON_DAYS,
  MAX_REPEAT_DAYS,
  moveSlot,
  removeSlot,
  renameSlot,
  setPlanningOptions,
  setSlotRule,
  WEEKDAY_NAMES,
  type Effort,
  type MealPlan,
  type ValidationIssue,
} from '../../domain';

type Edit = (change: (plan: MealPlan) => MealPlan) => void;

interface SettingsFormProps {
  plan: MealPlan;
  issues: ValidationIssue[];
  onEdit: Edit;
}

const errorAt = (issues: ValidationIssue[], path: string) => issues.find((i) => i.path === path)?.message;

const IntField = ({ label, hint, value, max, error, onChange }: {
  label: string; hint: string; value: number; max: number; error?: string | undefined; onChange: (value: number) => void;
}) => (
  <label className={`field${error ? ' field--invalid' : ''}`}>
    <span className="field__label">{label}</span>
    <input type="number" inputMode="numeric" min={0} max={max} step={1} value={Number.isNaN(value) ? '' : value}
      onChange={(e) => onChange(e.target.value === '' ? Number.NaN : Number(e.target.value))} />
    {error && <span className="field__error">{error}</span>}
    <span className="field__hint">{hint}</span>
  </label>
);

/** Which meals of the day exist, when they are planned and how far ahead. */
export const SettingsForm = ({ plan, issues, onEdit }: SettingsFormProps) => {
  const { slots, week, horizonDays, minRepeatDays } = plan.settings;

  const remove = (slotId: string, name: string) => {
    const uses = plan.entries.filter((e) => e.slotId === slotId).length;
    const message = uses > 0
      ? `«${name}» entfernen? ${uses} Einträge im Plan (auch im Verlauf) werden ebenfalls entfernt.`
      : `«${name}» entfernen?`;
    if (window.confirm(message)) onEdit((p) => removeSlot(p, slotId));
  };

  return (
    <div className="stack">
      <section className="card">
        <h2>Mahlzeiten am Tag</h2>
        <p className="muted">Welche Mahlzeiten ihr plant, in der Reihenfolge des Tages.</p>
        <ul className="slots">
          {slots.map((slot, index) => {
            const error = errorAt(issues, `settings.slots.${index}.name`);
            return (
              <li key={slot.id} className="slot-row">
                <label className={`field field--text${error ? ' field--invalid' : ''}`}>
                  <span className="visually-hidden">Name</span>
                  <input value={slot.name} maxLength={100} onChange={(e) => onEdit((p) => renameSlot(p, slot.id, e.target.value))} />
                  {error && <span className="field__error">{error}</span>}
                </label>
                <span className="row-actions">
                  <button type="button" className="button button--ghost button--icon" aria-label="Nach oben" disabled={index === 0}
                    onClick={() => onEdit((p) => moveSlot(p, slot.id, -1))}>↑</button>
                  <button type="button" className="button button--ghost button--icon" aria-label="Nach unten" disabled={index === slots.length - 1}
                    onClick={() => onEdit((p) => moveSlot(p, slot.id, 1))}>↓</button>
                  <button type="button" className="button button--ghost button--icon" aria-label={`${slot.name} entfernen`}
                    disabled={slots.length === 1} onClick={() => remove(slot.id, slot.name)}>✕</button>
                </span>
              </li>
            );
          })}
        </ul>
        <button type="button" className="button" onClick={() => onEdit(addSlot)}>+ Mahlzeit hinzufügen</button>
      </section>

      <section className="card">
        <h2>Wochenablauf</h2>
        <p className="muted">
          Pro Wochentag: welche Mahlzeiten geplant werden und wie viel Aufwand drinliegt.
          Aufwändige Gerichte werden nur dort vorgeschlagen, wo «auch aufwändig» steht.
        </p>
        <div className="table-scroll">
          <table className="table week-table">
            <thead>
              <tr>
                <th>Tag</th>
                {slots.map((slot) => <th key={slot.id}>{slot.name}</th>)}
              </tr>
            </thead>
            <tbody>
              {WEEKDAY_NAMES.map((dayName, day) => (
                <tr key={dayName}>
                  <td>{dayName}</td>
                  {slots.map((slot) => {
                    const rule = week[day]?.find((r) => r.slotId === slot.id);
                    return (
                      <td key={slot.id}>
                        <select value={rule?.maxEffort ?? ''} aria-label={`${slot.name} am ${dayName}`}
                          className={rule ? '' : 'select--off'}
                          onChange={(e) => onEdit((p) => setSlotRule(p, day, slot.id, (e.target.value || null) as Effort | null))}>
                          <option value="">– nicht planen –</option>
                          {EFFORTS.map((effort) => <option key={effort} value={effort}>{MAX_EFFORT_LABELS[effort]}</option>)}
                        </select>
                      </td>
                    );
                  })}
                </tr>
              ))}
            </tbody>
          </table>
        </div>
      </section>

      <section className="card">
        <h2>Planung</h2>
        <div className="form-groups">
          <IntField label="Plan reicht (Tage)" max={MAX_HORIZON_DAYS} value={horizonDays}
            error={errorAt(issues, 'settings.horizonDays')}
            hint="Wie viele Tage ab heute der Plan zeigt und vorschlägt, z. B. 14 für zwei Wochen."
            onChange={(v) => onEdit((p) => setPlanningOptions(p, { horizonDays: v }))} />
          <IntField label="Frühestens wieder nach (Tagen)" max={MAX_REPEAT_DAYS} value={minRepeatDays}
            error={errorAt(issues, 'settings.minRepeatDays')}
            hint="Ein Gericht wird innerhalb dieser Anzahl Tage nicht nochmals vorgeschlagen."
            onChange={(v) => onEdit((p) => setPlanningOptions(p, { minRepeatDays: v }))} />
        </div>
      </section>
    </div>
  );
};
