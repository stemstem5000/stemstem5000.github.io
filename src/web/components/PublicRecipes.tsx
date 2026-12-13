import { useState } from 'react';
import { changedSincePublished, detachMeal, importedMeal, importRecipe, updateMeal, type Meal, type MealPlan } from '../../domain';
import { describeError } from '../errors';
import { usePublicRecipes, type PublicEntry } from '../publicRecipes';
import { EFFORT_SHORT, LinkedText, MealPhoto, recipeExcerpt } from './mealParts';
import { Modal } from './Modal';

type Edit = (change: (plan: MealPlan) => MealPlan) => void;

const matches = (entry: PublicEntry, query: string) => {
  const q = query.trim().toLocaleLowerCase('de');
  if (q === '') return true;
  const { name, tags, recipe } = entry.recipe;
  return [name, entry.author, ...tags, recipe].some((text) => text.toLocaleLowerCase('de').includes(q));
};

interface ListProps {
  plan: MealPlan;
  onEdit: Edit;
  /** After importing or copying: show the meal in the household's own list. */
  onTaken: (mealId: string) => void;
}

/** What all households published. Importing keeps the recipe linked to its author; a copy is the household's own. */
export const PublicRecipeList = ({ plan, onEdit, onTaken }: ListProps) => {
  const api = usePublicRecipes();
  const [query, setQuery] = useState('');
  const [open, setOpen] = useState<{ householdId: string; recipeId: string } | null>(null);
  if (!api) return null;
  const { state } = api;

  if (state.kind === 'loading') return <p className="muted">Lade veröffentlichte Rezepte …</p>;
  if (state.kind === 'error') {
    return (
      <div className="stack">
        <p className="banner banner--error" role="alert">{state.message}</p>
        <div><button type="button" className="button" onClick={api.reload}>Erneut versuchen</button></div>
      </div>
    );
  }

  const shown = state.entries.filter((e) => matches(e, query));
  const openEntry = open ? api.find(open.householdId, open.recipeId) : undefined;

  const take = (entry: PublicEntry, copy: boolean) => {
    const result = importRecipe(plan, entry.recipe, copy);
    onEdit((p) => (p === plan ? result.plan : importRecipe(p, entry.recipe, copy).plan));
    setOpen(null);
    onTaken(result.mealId);
  };

  return (
    <>
      <div className="meal-toolbar">
        <p className="muted meal-toolbar__note">Ändern kann ein Rezept nur der Haushalt, der es veröffentlicht hat.</p>
        <div className="meal-toolbar__filters">
          {state.entries.length > 1 && (
            <input type="search" value={query} placeholder="Suchen" aria-label="Veröffentlichte Rezepte suchen" onChange={(e) => setQuery(e.target.value)} />
          )}
          <button type="button" className="button button--ghost" onClick={api.reload}>Aktualisieren</button>
        </div>
      </div>

      {state.entries.length === 0 ? (
        <p className="empty">Noch keine veröffentlichten Rezepte. Öffne eines eurer Gerichte und wähle «Veröffentlichen».</p>
      ) : shown.length === 0 ? (
        <p className="empty">Kein Rezept passt zu «{query}».</p>
      ) : (
        <ul className="meal-grid">
          {shown.map((entry) => {
            const taken = importedMeal(plan, entry.recipe);
            const excerpt = recipeExcerpt(entry.recipe.recipe);
            return (
              <li key={`${entry.recipe.householdId}/${entry.recipe.recipeId}`}>
                <button type="button" className="meal-card" onClick={() => setOpen(entry.recipe)}>
                  <MealPhoto meal={entry.recipe} className="meal-card__photo">
                    <span className="meal-card__badges">
                      {entry.own && <span className="badge">eigenes</span>}
                      {taken && <span className="badge badge--due">übernommen</span>}
                    </span>
                  </MealPhoto>
                  <span className="meal-card__body">
                    <span className="meal-card__name">{entry.recipe.name}</span>
                    <span className="meal-card__meta">
                      <span title="Von">👤 {entry.author}</span>
                      <span title="Aufwand">⏱ {EFFORT_SHORT[entry.recipe.effort]}</span>
                    </span>
                    {entry.recipe.tags.length > 0 && (
                      <span className="meal-card__tags">{entry.recipe.tags.map((t) => <span key={t} className="tag">{t}</span>)}</span>
                    )}
                    {excerpt
                      ? <span className="meal-card__recipe">{excerpt}</span>
                      : <span className="meal-card__recipe meal-card__recipe--empty">Ohne Rezepttext</span>}
                  </span>
                </button>
              </li>
            );
          })}
        </ul>
      )}
      {state.rejected > 0 && (
        <p className="muted">
          {state.rejected === 1
            ? 'Eine Datei wird nicht angezeigt: Sie stammt nicht vom angegebenen Haushalt oder wurde danach von jemand anderem verändert.'
            : `${state.rejected} Dateien werden nicht angezeigt: Sie stammen nicht vom angegebenen Haushalt oder wurden danach von jemand anderem verändert.`}
        </p>
      )}

      {openEntry && (
        <PublicRecipeDetail entry={openEntry} imported={importedMeal(plan, openEntry.recipe)} onClose={() => setOpen(null)}
          onImport={() => take(openEntry, false)} onCopy={() => take(openEntry, true)} />
      )}
    </>
  );
};

interface DetailProps {
  entry: PublicEntry;
  imported: Meal | undefined;
  onImport: () => void;
  onCopy: () => void;
  onClose: () => void;
}

const PublicRecipeDetail = ({ entry, imported, onImport, onCopy, onClose }: DetailProps) => {
  const { recipe } = entry;
  return (
    <Modal label={recipe.name} onClose={onClose}>
      <MealPhoto meal={recipe} className="meal-detail__photo" />
      <div className="meal-detail">
        <div className="meal-detail__head">
          <h2>{recipe.name}</h2>
          <button type="button" className="button button--ghost button--icon" aria-label="Schliessen" onClick={onClose}>✕</button>
        </div>
        <p className="meal-detail__meta">
          <span>👤 {entry.own ? `${entry.author} (ihr)` : entry.author}</span>
          <span>⏱ {EFFORT_SHORT[recipe.effort]}</span>
          {recipe.tags.map((t) => <span key={t} className="tag">{t}</span>)}
        </p>
        {recipe.recipe.trim()
          ? <div className="recipe"><LinkedText text={recipe.recipe} /></div>
          : <p className="empty">Ohne Rezepttext.</p>}
        {entry.own ? (
          <p className="muted">Das ist euer Rezept. Ändern könnt ihr es unter «Eigene» beim Gericht.</p>
        ) : imported ? (
          <p className="muted">Ist in eurem Repertoire als «{imported.name}». Neue Versionen kommen von selbst.</p>
        ) : (
          <p className="muted">
            «Übernehmen» nimmt das Rezept in euer Repertoire. Ändern kann es nur {entry.author}; neue Versionen kommen von selbst.
            «Als Kopie» macht ein eigenes Gericht daraus, das ihr frei bearbeiten könnt.
          </p>
        )}
        <div className="modal__actions">
          {!entry.own && !imported && <button type="button" className="button button--primary" onClick={onImport}>Übernehmen</button>}
          {!entry.own && <button type="button" className="button" onClick={onCopy}>Als Kopie übernehmen</button>}
          <button type="button" className="button button--ghost" onClick={onClose}>Schliessen</button>
        </div>
      </div>
    </Modal>
  );
};

/** For a meal imported from another household: where it comes from, and turning it into an own copy. */
export const SourceNote = ({ meal, onEdit }: { meal: Meal; onEdit: Edit }) => {
  const api = usePublicRecipes();
  if (!meal.source) return null;
  const author = api?.authorOf(meal.source.householdId) ?? 'einem anderen Haushalt';
  const gone = api?.state.kind === 'ready' && !api.find(meal.source.householdId, meal.source.recipeId);
  const copy = () => {
    if (window.confirm(`«${meal.name}» als eigene Kopie übernehmen? Ihr könnt es dann frei bearbeiten; Änderungen von ${author} kommen nicht mehr an.`)) {
      onEdit((p) => detachMeal(p, meal.id));
    }
  };
  return (
    <div className="public-panel">
      <p>
        <strong>Rezept von {author}.</strong>{' '}
        {gone
          ? 'Es ist nicht mehr veröffentlicht; ihr behaltet die letzte Version.'
          : 'Name, Foto, Aufwand, Stichworte und Rezept kann nur dieser Haushalt ändern. Wie oft und wann ihr es kocht, bestimmt ihr.'}
      </p>
      <button type="button" className="button" onClick={copy}>Als eigene Kopie übernehmen</button>
    </div>
  );
};

/** For an own meal in the shared mode: publishing it for the other households, updating or withdrawing it. */
export const PublishPanel = ({ meal, onEdit }: { meal: Meal; onEdit: Edit }) => {
  const api = usePublicRecipes();
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string>();
  if (!api || meal.source) return null;

  const entry = meal.published ? api.find(api.householdId, meal.published.recipeId) : undefined;
  const ready = api.state.kind === 'ready';
  const canPublish = meal.name.trim() !== '' && ready && !busy;

  const run = async (action: () => Promise<void>) => {
    setBusy(true);
    setError(undefined);
    try {
      await action();
    } catch (e) {
      setError(e instanceof Error && e.name === 'Error' ? e.message : describeError(e));
    } finally {
      setBusy(false);
    }
  };

  const publish = () => run(async () => {
    const published = await api.publish(meal);
    onEdit((p) => updateMeal(p, meal.id, { published }));
  });

  const withdraw = () => {
    if (!window.confirm(`«${meal.name}» nicht mehr veröffentlichen? Haushalte, die es übernommen haben, behalten die letzte Version.`)) return;
    void run(async () => {
      await api.withdraw(meal);
      onEdit((p) => updateMeal(p, meal.id, { published: null }));
    });
  };

  const status = api.changeStatus(meal.id);

  let text: string;
  if (!meal.published) text = 'Nur für euch. Veröffentlicht sehen es alle Haushalte und können es übernehmen; ändern könnt es nur ihr. Spätere Änderungen werden mit «Fertig» im Bearbeiten veröffentlicht.';
  else if (!ready) text = 'Veröffentlicht.';
  else if (!entry) text = 'Veröffentlicht, aber im Repository nicht mehr zu finden – vielleicht hat es jemand gelöscht.';
  else if (status?.kind === 'publishing' || busy) text = 'Veröffentlicht. Die Änderungen werden gerade veröffentlicht …';
  else if (status?.kind === 'failed') text = `Veröffentlicht, aber die Änderungen konnten nicht veröffentlicht werden: ${status.message}`;
  else if (status?.kind === 'pending') text = 'Veröffentlicht. Seither geändert: die anderen sehen noch die alte Version.';
  else text = 'Veröffentlicht und aktuell. Änderungen werden mit «Fertig» im Bearbeiten veröffentlicht.';

  return (
    <div className="public-panel">
      <p><strong>Für andere Haushalte:</strong> {text}</p>
      <div className="button-row">
        {!meal.published && (
          <button type="button" className="button" disabled={!canPublish} onClick={() => void publish()}>
            {busy ? 'Wird veröffentlicht …' : 'Veröffentlichen'}
          </button>
        )}
        {meal.published && ready && (!entry || status?.kind === 'pending' || status?.kind === 'failed') && (
          <button type="button" className="button" disabled={!canPublish} onClick={() => void publish()}>
            {busy ? 'Wird veröffentlicht …' : !entry ? 'Erneut veröffentlichen' : status?.kind === 'failed' ? 'Nochmals versuchen' : 'Änderungen veröffentlichen'}
          </button>
        )}
        {meal.published && (
          <button type="button" className="button button--ghost" disabled={busy || !ready || status?.kind === 'publishing'} onClick={withdraw}>Zurückziehen</button>
        )}
      </div>
      {error && <p className="banner banner--error" role="alert">{error}</p>}
    </div>
  );
};
