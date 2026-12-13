import { useState } from 'react';
import {
  EFFORT_LABELS,
  EFFORTS,
  FREQUENCIES,
  FREQUENCY_LABELS,
  MAX_INGREDIENTS_LENGTH,
  MAX_RECIPE_LENGTH,
  parseTags,
  removeMeal,
  updateMeal,
  type Meal,
  type MealPlan,
  type MealStatus,
  type ValidationIssue,
} from '../../domain';
import { describeError } from '../errors';
import { rememberPhoto, shrinkImage, usePhotoSource } from '../photos';
import { usePublicRecipes } from '../publicRecipes';
import { EFFORT_SHORT, FREQUENCY_SHORT, isDue, LinkedText, MealPhoto, RecipeView, statusText } from './mealParts';
import { Modal } from './Modal';
import { PublishPanel, SourceNote } from './PublicRecipes';

type Edit = (change: (plan: MealPlan) => MealPlan) => void;

const slotNames = (plan: MealPlan, meal: Meal): string =>
  meal.slotIds.length === 0
    ? plan.settings.slots.map((s) => s.name).join(', ')
    : plan.settings.slots.filter((s) => meal.slotIds.includes(s.id)).map((s) => s.name).join(', ');

interface DetailProps {
  plan: MealPlan;
  meal: Meal;
  status: MealStatus | undefined;
  /** Opens the editor. */
  onEdit: () => void;
  /** Changes the plan directly, e.g. publishing. */
  onChange: Edit;
  onClose: () => void;
}

/** Reading a meal: photo, the whole recipe and the details. Changing it takes «Bearbeiten». */
export const MealDetail = ({ plan, meal, status, onEdit, onChange, onClose }: DetailProps) => (
  <Modal label={meal.name} onClose={onClose}>
    <MealPhoto meal={meal} className="meal-detail__photo" />
    <div className="meal-detail">
      <div className="meal-detail__head">
        <h2>{meal.name}</h2>
        <button type="button" className="button button--ghost button--icon" aria-label="Schliessen" onClick={onClose}>✕</button>
      </div>
      <p className="meal-detail__meta">
        <span>↻ {FREQUENCY_SHORT[meal.frequency]}</span>
        <span>⏱ {EFFORT_SHORT[meal.effort]}</span>
        {plan.settings.slots.length > 1 && <span>🍽 {slotNames(plan, meal)}</span>}
        {!meal.active && <span className="tag">pausiert</span>}
        {meal.active && isDue(status) && <span className="tag tag--due">fällig</span>}
        {meal.tags.map((t) => <span key={t} className="tag">{t}</span>)}
      </p>
      <p className="meal-detail__status">
        {statusText(status)}
        {status && status.timesEaten > 0 && ` · ${status.timesEaten}× im Plan`}
      </p>
      <RecipeView ingredients={meal.ingredients} recipe={meal.recipe}
        empty={meal.source ? 'Ohne Rezepttext.' : 'Noch kein Rezept. Unter «Bearbeiten» kannst du Zutaten und Zubereitung erfassen.'} />
      {meal.note.trim() && <p className="recipe-note"><LinkedText text={meal.note} /></p>}
      <SourceNote meal={meal} onEdit={onChange} />
      <PublishPanel meal={meal} onEdit={onChange} />
      <div className="modal__actions">
        <button type="button" className="button button--primary" onClick={onEdit}>{meal.source ? 'Planung anpassen' : 'Bearbeiten'}</button>
        <button type="button" className="button button--ghost" onClick={onClose}>Schliessen</button>
      </div>
    </div>
  </Modal>
);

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
      <span className="field__hint">An Nachbartagen werden möglichst keine Gerichte mit gleichem Stichwort vorgeschlagen.</span>
    </label>
  );
};

const PhotoField = ({ meal, onChange }: { meal: Meal; onChange: (photoId: string | null) => void }) => {
  const source = usePhotoSource();
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string>();

  const choose = async (file: File) => {
    setBusy(true);
    setError(undefined);
    try {
      const dataUrl = await shrinkImage(file);
      const id = await source.add(dataUrl);
      rememberPhoto(id, dataUrl);
      onChange(id);
    } catch (e) {
      setError(e instanceof Error && e.name === 'Error' ? e.message : describeError(e));
    } finally {
      setBusy(false);
    }
  };

  return (
    <div className="field field--wide photo-field">
      <span className="field__label">Foto</span>
      <div className="photo-field__row">
        <MealPhoto meal={meal} className="photo-field__preview" />
        <div className="button-row">
          <label className={`button${busy ? ' button--disabled' : ''}`}>
            {busy ? 'Wird gespeichert …' : meal.photoId ? 'Anderes Foto …' : 'Foto wählen …'}
            <input type="file" accept="image/*" className="visually-hidden" disabled={busy}
              onChange={(e) => {
                const file = e.target.files?.[0];
                e.target.value = '';
                if (file) void choose(file);
              }} />
          </label>
          {meal.photoId && !busy && (
            <button type="button" className="button button--ghost" onClick={() => onChange(null)}>Foto entfernen</button>
          )}
        </div>
      </div>
      {error && <p className="banner banner--error" role="alert">{error}</p>}
    </div>
  );
};

interface EditorProps {
  plan: MealPlan;
  meal: Meal;
  /** Position in plan.meals, to find its validation issues. */
  index: number;
  issues: ValidationIssue[];
  status: MealStatus | undefined;
  onEdit: Edit;
  onDone: () => void;
  onRemoved: () => void;
}

const errorAt = (issues: ValidationIssue[], path: string) => issues.find((i) => i.path === path)?.message;

/** Changing a meal. Every change applies at once (and is saved like any other change). */
export const MealEditor = ({ plan, meal, index, issues, status, onEdit, onDone, onRemoved }: EditorProps) => {
  const update = (changes: Partial<Omit<Meal, 'id'>>) => onEdit((p) => updateMeal(p, meal.id, changes));
  const slots = plan.settings.slots;
  const uses = plan.entries.filter((e) => e.mealId === meal.id).length;
  const nameError = errorAt(issues, `meals.${index}.name`);
  const recipeError = errorAt(issues, `meals.${index}.recipe`);
  const ingredientsError = errorAt(issues, `meals.${index}.ingredients`);
  const noteError = errorAt(issues, `meals.${index}.note`);
  const publicRecipes = usePublicRecipes();
  /** An imported recipe: only how it is planned can be changed here. */
  const imported = meal.source !== null;

  const remove = async () => {
    const message = (uses > 0
      ? `«${meal.name}» entfernen? Es steht ${uses}× im Plan (auch im Verlauf); diese Einträge werden ebenfalls entfernt. `
        + 'Tipp: «Im Vorschlag» ausschalten behält den Verlauf.'
      : `«${meal.name}» entfernen?`)
      + (meal.published ? ' Es wird auch nicht mehr veröffentlicht.' : '');
    if (!window.confirm(message)) return;
    if (meal.published && publicRecipes) {
      try {
        await publicRecipes.withdraw(meal);
      } catch (e) {
        window.alert(`Das Rezept konnte nicht zurückgezogen werden, das Gericht bleibt deshalb: ${describeError(e)}`);
        return;
      }
    }
    onRemoved();
    onEdit((p) => removeMeal(p, meal.id));
  };

  const toggleSlot = (slotId: string, on: boolean) => {
    // An empty list means «every slot»; unticking one makes the list explicit.
    const current = meal.slotIds.length === 0 ? slots.map((s) => s.id) : meal.slotIds;
    const next = on ? [...current, slotId] : current.filter((s) => s !== slotId);
    update({ slotIds: next.length === slots.length ? [] : slots.map((s) => s.id).filter((id) => next.includes(id)) });
  };

  return (
    <Modal label={`${meal.name} bearbeiten`} onClose={onDone}>
      <div className="meal-detail meal-editor">
        <div className="meal-detail__head">
          <h2>{imported ? `${meal.name}: Planung` : 'Gericht bearbeiten'}</h2>
          <button type="button" className="button button--ghost button--icon" aria-label="Fertig" onClick={onDone}>✕</button>
        </div>

        {imported ? (
          <div className="field--wide"><SourceNote meal={meal} onEdit={onEdit} /></div>
        ) : (
          <>
            <label className={`field field--wide${nameError ? ' field--invalid' : ''}`}>
              <span className="field__label">Name</span>
              <input value={meal.name} maxLength={100} aria-invalid={Boolean(nameError)} onChange={(e) => update({ name: e.target.value })} />
              {nameError && <span className="field__error">{nameError}</span>}
            </label>
            <PhotoField meal={meal} onChange={(photoId) => update({ photoId })} />
          </>
        )}

        <label className="field">
          <span className="field__label">Wie oft</span>
          <select value={meal.frequency} onChange={(e) => update({ frequency: e.target.value as Meal['frequency'] })}>
            {FREQUENCIES.map((f) => <option key={f} value={f}>{FREQUENCY_LABELS[f]}</option>)}
          </select>
        </label>
        {!imported && <label className="field">
          <span className="field__label">Aufwand</span>
          <select value={meal.effort} onChange={(e) => update({ effort: e.target.value as Meal['effort'] })}>
            {EFFORTS.map((f) => <option key={f} value={f}>{EFFORT_LABELS[f]}</option>)}
          </select>
          <span className="field__hint">An welchen Tagen das passt, legst du in den Einstellungen fest.</span>
        </label>}

        {!imported && <TagsField meal={meal} onEdit={onEdit} />}

        <label className="field">
          <span className="field__label">Zuletzt gekocht (vor dem Plan)</span>
          <input type="date" value={meal.lastCooked ?? ''} onChange={(e) => update({ lastCooked: e.target.value || null })} />
          <span className="field__hint">Damit der erste Vorschlag weiss, was länger her ist. Danach zählt der Plan.</span>
        </label>

        {slots.length > 1 && (
          <fieldset className="field checkbox-group field--wide">
            <legend className="field__label">Passt zu</legend>
            {slots.map((slot) => (
              <label key={slot.id} className="checkbox">
                <input type="checkbox" checked={meal.slotIds.length === 0 || meal.slotIds.includes(slot.id)}
                  onChange={(e) => toggleSlot(slot.id, e.target.checked)} />
                {slot.name}
              </label>
            ))}
          </fieldset>
        )}

        {!imported && (
          <>
            <label className={`field${ingredientsError ? ' field--invalid' : ''}`}>
              <span className="field__label">Zutaten (eine pro Zeile)</span>
              <textarea className="recipe-input" value={meal.ingredients} maxLength={MAX_INGREDIENTS_LENGTH} rows={12}
                placeholder={'Für 4 Personen\n400 g Pasta\n1 Zwiebel\n\nFür die Sauce:\n…'} onChange={(e) => update({ ingredients: e.target.value })} />
              {ingredientsError && <span className="field__error">{ingredientsError}</span>}
            </label>
            <label className={`field${recipeError ? ' field--invalid' : ''}`}>
              <span className="field__label">Zubereitung</span>
              <textarea className="recipe-input" value={meal.recipe} maxLength={MAX_RECIPE_LENGTH} rows={12}
                placeholder={'1. …\n2. …'} onChange={(e) => update({ recipe: e.target.value })} />
              {recipeError && <span className="field__error">{recipeError}</span>}
            </label>
          </>
        )}

        <label className={`field field--wide${noteError ? ' field--invalid' : ''}`}>
          <span className="field__label">Notiz (z. B. Link zum Originalrezept)</span>
          <textarea value={meal.note} maxLength={500} rows={2} onChange={(e) => update({ note: e.target.value })} />
          {noteError && <span className="field__error">{noteError}</span>}
        </label>

        <div className="meal__detail-actions field--wide">
          <label className="checkbox">
            <input type="checkbox" checked={meal.active} onChange={(e) => update({ active: e.target.checked })} />
            Im Vorschlag (ausschalten pausiert das Gericht, z. B. ausserhalb der Saison)
          </label>
          {status && status.timesEaten > 0 && <span className="muted">{status.timesEaten}× im Verlauf</span>}
        </div>

        <div className="modal__actions field--wide">
          <button type="button" className="button button--primary" onClick={onDone}>Fertig</button>
          <button type="button" className="button button--ghost button--danger" onClick={() => void remove()}>Gericht entfernen</button>
        </div>
      </div>
    </Modal>
  );
};
