import { useState, type DragEvent } from 'react';
import {
  addDays,
  dateRange,
  effortRank,
  EFFORT_LABELS,
  ENTRY_KIND_LABELS,
  findEntry,
  isoWeek,
  MAX_EFFORT_LABELS,
  planDates,
  rerollSlot,
  rulesForDate,
  setEntry,
  suggestPlan,
  swapEntries,
  togglePinned,
  weekdayIndex,
  type EntryContent,
  type IsoDate,
  type MealPlan,
  type SlotRef,
  type SlotRule,
} from '../../domain';
import { formatDay } from '../format';
import { MealPhoto } from './mealParts';

type Edit = (change: (plan: MealPlan) => MealPlan) => void;

interface PlanViewProps {
  plan: MealPlan;
  today: IsoDate;
  onEdit: Edit;
  onGoToMeals: () => void;
}

const HISTORY_DAYS = 14;
const DRAG_TYPE = 'application/x-meal-slot';

const newSeed = () => Math.floor(Math.random() * 2 ** 32);
const sameSlot = (a: SlotRef | undefined, b: SlotRef) => a !== undefined && a.date === b.date && a.slotId === b.slotId;

const valueOf = (content: { kind: string; mealId: string | null } | undefined): string =>
  content === undefined ? '' : content.kind === 'meal' ? `meal:${content.mealId}` : content.kind;

const contentOf = (value: string): EntryContent | null => {
  if (value === '') return null;
  if (value.startsWith('meal:')) return { kind: 'meal', mealId: value.slice(5) };
  return { kind: value as 'out' | 'leftovers' };
};

interface CellProps {
  plan: MealPlan;
  date: IsoDate;
  slotId: string;
  rule: SlotRule | undefined;
  isPast: boolean;
  moving: SlotRef | undefined;
  onEdit: Edit;
  onStartMove: (slot: SlotRef | undefined) => void;
  onReroll: (slot: SlotRef) => void;
  /** Swaps the contents of two slots. */
  onSwap: (source: SlotRef, target: SlotRef) => void;
}

const SlotCell = ({ plan, date, slotId, rule, isPast, moving, onEdit, onStartMove, onReroll, onSwap }: CellProps) => {
  const [dragOver, setDragOver] = useState(false);
  const ref: SlotRef = { date, slotId };
  const entry = findEntry(plan, date, slotId);
  const slot = plan.settings.slots.find((s) => s.id === slotId);
  const meal = entry?.kind === 'meal' ? plan.meals.find((m) => m.id === entry.mealId) : undefined;
  const isSource = sameSlot(moving, ref);
  const isTarget = moving !== undefined && !isSource;
  const tooMuchEffort = meal && rule && effortRank(meal.effort) > effortRank(rule.maxEffort);

  const state = entry === undefined ? 'empty' : entry.pinned || entry.kind !== 'meal' ? 'pinned' : 'suggested';
  const className = ['cell', `cell--${state}`, isSource && 'cell--source', isTarget && 'cell--target', dragOver && 'cell--dragover']
    .filter(Boolean).join(' ');

  const onDragOver = (event: DragEvent) => {
    if (!event.dataTransfer.types.includes(DRAG_TYPE)) return;
    event.preventDefault();
    setDragOver(true);
  };
  const onDrop = (event: DragEvent) => {
    event.preventDefault();
    setDragOver(false);
    const raw = event.dataTransfer.getData(DRAG_TYPE);
    if (raw) onSwap(JSON.parse(raw) as SlotRef, ref);
  };

  return (
    <div className={className} onDragOver={onDragOver} onDragLeave={() => setDragOver(false)} onDrop={onDrop}>
      <div className="cell__head">
        <span className="cell__slot">{slot?.name ?? '?'}</span>
        {rule && <span className="cell__rule">{MAX_EFFORT_LABELS[rule.maxEffort]}</span>}
        <span className="cell__actions">
          {entry?.kind === 'meal' && (
            <button type="button" className={`icon-button${entry.pinned ? ' icon-button--on' : ''}`}
              aria-pressed={entry.pinned} title={entry.pinned ? 'Fixiert – Lösen' : 'Fixieren (bleibt bei neuem Vorschlag)'}
              aria-label={entry.pinned ? 'Lösen' : 'Fixieren'} onClick={() => onEdit((p) => togglePinned(p, date, slotId))}>
              📌
            </button>
          )}
          {!isPast && (
            <button type="button" className="icon-button" title="Anderes Gericht vorschlagen" aria-label="Anderes Gericht vorschlagen"
              onClick={() => onReroll(ref)}>
              🎲
            </button>
          )}
          <button type="button" className={`icon-button drag-handle${isSource ? ' icon-button--on' : ''}`} draggable
            title="Verschieben: ziehen oder antippen und Ziel wählen" aria-label="Verschieben"
            onClick={() => onStartMove(isSource ? undefined : ref)}
            onDragStart={(e) => {
              e.dataTransfer.setData(DRAG_TYPE, JSON.stringify(ref));
              e.dataTransfer.effectAllowed = 'move';
            }}>
            ⇄
          </button>
        </span>
      </div>

      <div className="cell__body">
        {meal && <MealPhoto meal={meal} className="cell__photo" />}
        <div className="cell__main">
          {isTarget ? (
            <button type="button" className="button button--primary cell__drop" onClick={() => onSwap(moving, ref)}>
              Hierhin tauschen
            </button>
          ) : (
            <select className="cell__select" value={valueOf(entry)} aria-label={`${slot?.name ?? ''} am ${formatDay(date)}`}
              onChange={(e) => onEdit((p) => setEntry(p, date, slotId, contentOf(e.target.value)))}>
              <option value="">– leer –</option>
              <optgroup label="Gerichte">
                {[...plan.meals].sort((a, b) => a.name.localeCompare(b.name, 'de')).map((m) => (
                  <option key={m.id} value={`meal:${m.id}`}>{m.name || '(ohne Name)'}{m.active ? '' : ' (pausiert)'}</option>
                ))}
              </optgroup>
              <optgroup label="Anderes">
                <option value="out">{ENTRY_KIND_LABELS.out}</option>
                <option value="leftovers">{ENTRY_KIND_LABELS.leftovers}</option>
              </optgroup>
            </select>
          )}

          <span className="cell__meta">
            {state === 'suggested' && <span className="tag tag--suggested">Vorschlag</span>}
            {meal && <span>{EFFORT_LABELS[meal.effort]}</span>}
            {tooMuchEffort && <span className="cell__warn">aufwändiger als vorgesehen</span>}
          </span>
        </div>
      </div>
    </div>
  );
};

interface DayProps extends Omit<CellProps, 'slotId' | 'rule' | 'isPast'> {
  today: IsoDate;
}

/** The slots shown on a day: those planned on the weekday plus any other slot that holds an entry. */
const DayRow = ({ plan, date, today, ...rest }: DayProps) => {
  const rules = rulesForDate(plan, date);
  const slotIds = plan.settings.slots
    .map((s) => s.id)
    .filter((id) => rules.some((r) => r.slotId === id) || findEntry(plan, date, id) !== undefined);
  const label = date === today ? 'Heute' : date === addDays(today, 1) ? 'Morgen' : undefined;

  return (
    <li className={`day${date === today ? ' day--today' : ''}`}>
      <div className="day__label">
        <span className="day__date">{formatDay(date)}</span>
        {label && <span className="day__relative">{label}</span>}
      </div>
      <div className="day__slots">
        {slotIds.length === 0 && <span className="muted day__none">nichts geplant</span>}
        {slotIds.map((slotId) => (
          <SlotCell key={slotId} plan={plan} date={date} slotId={slotId} rule={rules.find((r) => r.slotId === slotId)}
            isPast={date < today} {...rest} />
        ))}
      </div>
    </li>
  );
};

const DayList = ({ dates, ...props }: Omit<DayProps, 'date'> & { dates: IsoDate[] }) => (
  <ol className="days">
    {dates.map((date, i) => (
      <DayListItem key={date} date={date} showWeek={i === 0 || weekdayIndex(date) === 0} {...props} />
    ))}
  </ol>
);

const DayListItem = ({ showWeek, ...props }: DayProps & { showWeek: boolean }) => (
  <>
    {showWeek && <li className="week-divider" aria-hidden="true">KW {isoWeek(props.date)}</li>}
    <DayRow {...props} />
  </>
);

/** The plan for the coming days, plus the recent past that counts as history. */
export const PlanView = ({ plan, today, onEdit, onGoToMeals }: PlanViewProps) => {
  const [moving, setMoving] = useState<SlotRef>();
  const [notice, setNotice] = useState<string>();
  const dates = planDates(plan, today);
  const pastDates = dateRange(addDays(today, -HISTORY_DAYS), HISTORY_DAYS).reverse();
  const end = dates[dates.length - 1] ?? today;

  const openSlots = dates.flatMap((date) => rulesForDate(plan, date).filter((r) => findEntry(plan, date, r.slotId) === undefined)).length;
  const suggestions = plan.entries.filter((e) => e.date >= today && e.date <= end && e.kind === 'meal' && !e.pinned).length;
  const hasActiveMeals = plan.meals.some((m) => m.active);

  const swap = (source: SlotRef, target: SlotRef) => {
    onEdit((p) => swapEntries(p, source, target));
    setMoving(undefined);
  };

  const reroll = (slot: SlotRef) => {
    const seed = newSeed();
    if (rerollSlot(plan, slot, seed) === plan) {
      setNotice(`Für ${formatDay(slot.date)} passt gerade kein anderes Gericht (Aufwand, Abstand oder Mahlzeit). Wähle direkt eines aus der Liste.`);
      return;
    }
    setNotice(undefined);
    onEdit((p) => rerollSlot(p, slot, seed));
  };

  const shared = { plan, today, moving, onEdit, onStartMove: setMoving, onReroll: reroll, onSwap: swap };

  return (
    <>
      <section className="card plan-head">
        <div className="plan-head__text">
          <h2>Plan {formatDay(today)} – {formatDay(end)}</h2>
          <p className="muted">
            {openSlots === 0 ? 'Alle Plätze belegt' : openSlots === 1 ? '1 offener Platz' : `${openSlots} offene Plätze`}
            {suggestions > 0 && ` · ${suggestions} ${suggestions === 1 ? 'Vorschlag' : 'Vorschläge'}`}
            {' · '}📌 fixiert bleibt bei einem neuen Vorschlag, ⇄ ziehen oder antippen zum Verschieben.
          </p>
        </div>
        {hasActiveMeals ? (
          <button type="button" className="button button--primary" onClick={() => onEdit((p) => suggestPlan(p, today, newSeed()))}>
            {suggestions > 0 ? 'Neu vorschlagen' : 'Plan vorschlagen'}
          </button>
        ) : (
          <button type="button" className="button button--primary" onClick={onGoToMeals}>Gerichte erfassen</button>
        )}
      </section>

      {notice && (
        <p className="banner" role="status">
          {notice}{' '}
          <button type="button" className="link-button" onClick={() => setNotice(undefined)}>OK</button>
        </p>
      )}

      {moving && (
        <p className="banner" role="status">
          {formatDay(moving.date)} wählen: Tippe auf «Hierhin tauschen» beim Ziel.{' '}
          <button type="button" className="link-button" onClick={() => setMoving(undefined)}>Abbrechen</button>
        </p>
      )}

      <section className="card">
        <DayList dates={dates} {...shared} />
      </section>

      <details className="card history">
        <summary>Frühere Tage</summary>
        <p className="muted">
          Was an vergangenen Tagen im Plan steht, gilt als gegessen und bestimmt, wann ein Gericht wieder dran ist.
          Wurde etwas anderes gekocht, hier korrigieren.
        </p>
        <DayList dates={pastDates} {...shared} />
      </details>
    </>
  );
};

