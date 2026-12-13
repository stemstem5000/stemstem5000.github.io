import { useState, type FormEvent } from 'react';
import { createMeal, mealStatuses, type IsoDate, type Meal, type MealPlan, type MealStatus, type ValidationIssue } from '../../domain';
import { cardExcerpt, EFFORT_SHORT, FREQUENCY_SHORT, isDue, MealPhoto, statusText } from './mealParts';
import { usePublicRecipes } from '../publicRecipes';
import { useStepDone } from '../steps';
import { MealDetail, MealEditor } from './MealDialogs';
import { PublicRecipeList } from './PublicRecipes';

type Edit = (change: (plan: MealPlan) => MealPlan) => void;
type SortOrder = 'list' | 'due' | 'name';

interface MealListProps {
  plan: MealPlan;
  today: IsoDate;
  issues: ValidationIssue[];
  onEdit: Edit;
}

/** Which meal is open, and whether it is being read or changed. */
type Open = { id: string; mode: 'view' | 'edit' } | null;

const matches = (meal: Meal, query: string) => {
  const q = query.trim().toLocaleLowerCase('de');
  if (q === '') return true;
  return [meal.name, ...meal.tags, meal.ingredients, meal.recipe, meal.note].some((text) => text.toLocaleLowerCase('de').includes(q));
};

const MealCard = ({ meal, status, invalid, onOpen }: { meal: Meal; status: MealStatus | undefined; invalid: boolean; onOpen: () => void }) => {
  const excerpt = cardExcerpt(meal);
  const publicRecipes = usePublicRecipes();
  return (
    <li>
      <button type="button" className={`meal-card${meal.active ? '' : ' meal-card--paused'}${invalid ? ' meal-card--invalid' : ''}`} onClick={onOpen}>
        <MealPhoto meal={meal} className="meal-card__photo">
          <span className="meal-card__badges">
            {!meal.active && <span className="badge">pausiert</span>}
            {meal.active && isDue(status) && <span className="badge badge--due">fällig</span>}
            {invalid && <span className="badge badge--invalid">Eingabe prüfen</span>}
            {meal.published && <span className="badge">öffentlich</span>}
          </span>
        </MealPhoto>
        <span className="meal-card__body">
          <span className="meal-card__name">{meal.name || 'Ohne Namen'}</span>
          <span className="meal-card__meta">
            <span title="Wie oft">↻ {FREQUENCY_SHORT[meal.frequency]}</span>
            <span title="Aufwand">⏱ {EFFORT_SHORT[meal.effort]}</span>
            {meal.source && <span title="Rezept von">👤 {publicRecipes?.authorOf(meal.source.householdId) ?? 'übernommen'}</span>}
          </span>
          {meal.tags.length > 0 && (
            <span className="meal-card__tags">{meal.tags.map((t) => <span key={t} className="tag">{t}</span>)}</span>
          )}
          {excerpt
            ? <span className="meal-card__recipe">{excerpt}</span>
            : <span className="meal-card__recipe meal-card__recipe--empty">Noch kein Rezept</span>}
          <span className="meal-card__status">{statusText(status)}</span>
        </span>
      </button>
    </li>
  );
};

/** The repertoire as cards with photo and the start of the recipe; reading and changing happens in a dialog. */
export const MealList = ({ plan, today, issues, onEdit }: MealListProps) => {
  const [newName, setNewName] = useState('');
  const [query, setQuery] = useState('');
  const [order, setOrder] = useState<SortOrder>('list');
  const [open, setOpen] = useState<Open>(null);
  const [view, setView] = useState<'own' | 'public'>('own');
  const publicRecipes = usePublicRecipes();
  const stepDone = useStepDone();
  /** Changes made in the reading view (publishing, copying) are finished steps. */
  const editAsStep = (change: (plan: MealPlan) => MealPlan) => {
    onEdit(change);
    stepDone();
  };
  const statuses = mealStatuses(plan, today);

  const add = (event: FormEvent) => {
    event.preventDefault();
    if (newName.trim() === '') return;
    const meal = createMeal(plan, newName.trim());
    onEdit((p) => (p.meals.some((m) => m.id === meal.id) ? p : { ...p, meals: [...p.meals, meal] }));
    setNewName('');
    setOpen({ id: meal.id, mode: 'edit' });
  };

  const indexed = plan.meals.map((meal, index) => ({ meal, index })).filter(({ meal }) => matches(meal, query));
  const sorted = order === 'name'
    ? [...indexed].sort((a, b) => a.meal.name.localeCompare(b.meal.name, 'de'))
    : order === 'due'
      ? [...indexed].sort((a, b) => (statuses.get(b.meal.id)?.dueRatio ?? Infinity) - (statuses.get(a.meal.id)?.dueRatio ?? Infinity))
      : indexed;

  const openIndex = open ? plan.meals.findIndex((m) => m.id === open.id) : -1;
  const openMeal = openIndex >= 0 ? plan.meals[openIndex] : undefined;
  // Meals with invalid input are marked, so they can be found and fixed.
  const invalid = new Set(issues.flatMap((i) => (i.path.startsWith('meals.') ? [plan.meals[Number(i.path.split('.')[1])]?.id] : [])));

  return (
    <section className="card">
      <div className="card__head">
        <div>
          <h2>Gerichte</h2>
          <p className="muted">
            {view === 'own'
              ? 'Euer Repertoire. Tippe auf ein Gericht, um das Rezept zu lesen oder es zu bearbeiten.'
              : 'Was andere Haushalte veröffentlicht haben. Tippe auf ein Rezept, um es zu lesen oder zu übernehmen.'}
          </p>
        </div>
        {publicRecipes && (
          <div className="tabs tabs--compact" role="tablist" aria-label="Rezepte">
            <button type="button" role="tab" aria-selected={view === 'own'} className={`tab${view === 'own' ? ' tab--active' : ''}`}
              onClick={() => setView('own')}>Eigene</button>
            <button type="button" role="tab" aria-selected={view === 'public'} className={`tab${view === 'public' ? ' tab--active' : ''}`}
              onClick={() => setView('public')}>Veröffentlicht</button>
          </div>
        )}
      </div>

      {view === 'public' && publicRecipes ? (
        <PublicRecipeList plan={plan} onEdit={editAsStep} onTaken={(id) => {
          setView('own');
          setOpen({ id, mode: 'view' });
        }} />
      ) : (
        <>
        <div className="meal-toolbar">
          <form className="add-meal" onSubmit={add}>
            <input value={newName} placeholder="Neues Gericht, z. B. Gemüsesuppe" maxLength={100} aria-label="Neues Gericht"
              onChange={(e) => setNewName(e.target.value)} />
            <button type="submit" className="button button--primary" disabled={newName.trim() === ''}>Hinzufügen</button>
          </form>
          {plan.meals.length > 1 && (
            <div className="meal-toolbar__filters">
              <input type="search" value={query} placeholder="Suchen" aria-label="Gerichte suchen" onChange={(e) => setQuery(e.target.value)} />
              <select value={order} aria-label="Sortieren" onChange={(e) => setOrder(e.target.value as SortOrder)}>
                <option value="list">wie erfasst</option>
                <option value="due">am längsten her</option>
                <option value="name">nach Name</option>
              </select>
            </div>
          )}
        </div>

        {plan.meals.length === 0 ? (
          <p className="empty">Noch keine Gerichte. Erfasst oben, was ihr regelmässig oder ab und zu kocht.</p>
        ) : sorted.length === 0 ? (
          <p className="empty">Kein Gericht passt zu «{query}».</p>
        ) : (
          <ul className="meal-grid">
            {sorted.map(({ meal }) => (
              <MealCard key={meal.id} meal={meal} status={statuses.get(meal.id)} invalid={invalid.has(meal.id)}
                onOpen={() => setOpen({ id: meal.id, mode: invalid.has(meal.id) ? 'edit' : 'view' })} />
            ))}
          </ul>
        )}
        </>
      )}

      {openMeal && open?.mode === 'view' && (
        <MealDetail plan={plan} meal={openMeal} status={statuses.get(openMeal.id)} onChange={editAsStep}
          onEdit={() => setOpen({ id: openMeal.id, mode: 'edit' })} onClose={() => setOpen(null)} />
      )}
      {openMeal && open?.mode === 'edit' && (
        <MealEditor plan={plan} meal={openMeal} index={openIndex} issues={issues} status={statuses.get(openMeal.id)} onEdit={onEdit}
          onDone={() => {
            setOpen({ id: openMeal.id, mode: 'view' });
            stepDone();
            publicRecipes?.publishChanges(openMeal.id);
          }}
          onRemoved={() => {
            setOpen(null);
            stepDone();
          }} />
      )}
    </section>
  );
};
