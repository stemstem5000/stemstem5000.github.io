import type { ReactNode } from 'react';
import { ingredientLines, type Effort, type Frequency, type Meal, type MealStatus } from '../../domain';
import { dishEmoji } from '../dishEmoji';
import { formatAgo, formatDay } from '../format';
import { usePhoto } from '../photos';

/** Small building blocks of the meal list and its dialogs. */

export const FREQUENCY_SHORT: Record<Frequency, string> = {
  often: '~wöchentlich',
  regular: '~alle 2–3 Wochen',
  occasional: '~monatlich',
  rare: '~alle 2–3 Monate',
};

export const EFFORT_SHORT: Record<Effort, string> = {
  quick: 'schnell',
  normal: 'normal',
  elaborate: 'aufwändig',
};

export const statusText = (status: MealStatus | undefined): string => {
  if (!status) return '';
  const parts = [status.daysSince === null ? 'noch nie gegessen' : `zuletzt ${formatAgo(status.daysSince)}`];
  if (status.nextPlanned) parts.push(`geplant ${formatDay(status.nextPlanned)}`);
  return parts.join(' · ');
};

export const isDue = (status: MealStatus | undefined): boolean =>
  status !== undefined && status.nextPlanned === null && status.dueRatio !== null && status.dueRatio >= 1;

/** What the card shows of a recipe: the ingredients if there are any, otherwise the start of the preparation. */
export const cardExcerpt = ({ ingredients, recipe }: { ingredients: string; recipe: string }): string => {
  const items = ingredientLines(ingredients).filter((l) => l.kind === 'item').map((l) => l.text);
  return items.length > 0 ? recipeExcerpt(items.join('\n')) : recipeExcerpt(recipe);
};

/** The start of the recipe on one line, for the card; the card cuts it off after a few lines. */
export const recipeExcerpt = (recipe: string, length = 260): string => {
  // List markers («- », «* », «1. ») are left out: on one line they only get in the way.
  const text = recipe.split('\n').map((line) => line.trim().replace(/^([-*•]|\d+[.)])\s+/, '')).filter(Boolean).join(' · ');
  return text.length > length ? `${text.slice(0, length).trimEnd()} …` : text;
};

/** A warm colour per meal, so meals without photo are still told apart at a glance. */
const placeholderHue = (name: string): number => {
  let hash = 0;
  for (const char of name) hash = (hash * 31 + char.charCodeAt(0)) % 360;
  return (hash * 7) % 360;
};

export const MealPhoto = ({ meal, className, children }: { meal: Pick<Meal, 'name' | 'photoId'> & { tags?: string[] }; className: string; children?: ReactNode }) => {
  const photo = usePhoto(meal.photoId);
  const hue = placeholderHue(meal.name);
  const emoji = dishEmoji(meal.name, meal.tags);
  return (
    <span className={`meal-photo ${className}`}
      style={photo.kind === 'ready' ? undefined : { background: `linear-gradient(135deg, hsl(${hue} 55% 82%), hsl(${(hue + 40) % 360} 60% 70%))` }}>
      {photo.kind === 'ready' && <img src={photo.url} alt="" loading="lazy" />}
      {photo.kind !== 'ready' && (
        <span className={`meal-photo__placeholder${emoji ? ' meal-photo__placeholder--emoji' : ''}`} aria-hidden="true">
          {photo.kind === 'loading' ? '' : emoji ?? (meal.name.trim()[0] ?? '🍽').toLocaleUpperCase('de')}
        </span>
      )}
      {children}
    </span>
  );
};

const URL_PATTERN = /(https?:\/\/[^\s<>"]+[^\s<>".,;:!?)\]])/g;

/** Plain text with web addresses as links; nothing else is interpreted. */
export const LinkedText = ({ text }: { text: string }) => (
  <>
    {text.split(URL_PATTERN).map((part, i) => (i % 2 === 1
      ? <a key={i} href={part} target="_blank" rel="noopener noreferrer">{part}</a>
      : part))}
  </>
);

/** Ingredients as a list and the preparation as text, for reading a recipe. */
export const RecipeView = ({ ingredients, recipe, empty }: { ingredients: string; recipe: string; empty: string }) => {
  const lines = ingredientLines(ingredients);
  if (lines.length === 0 && recipe.trim() === '') return <p className="empty">{empty}</p>;
  return (
    <div className="recipe-parts">
      {lines.length > 0 && (
        <section className="recipe-section">
          <h3>Zutaten</h3>
          <ul className="ingredients">
            {lines.map((line, i) => (line.kind === 'item'
              ? <li key={i}><LinkedText text={line.text} /></li>
              : <li key={i} className={`ingredients__${line.kind}`}>{line.text}</li>))}
          </ul>
        </section>
      )}
      {recipe.trim() !== '' && (
        <section className="recipe-section">
          <h3>Zubereitung</h3>
          <div className="recipe"><LinkedText text={recipe.trim()} /></div>
        </section>
      )}
    </div>
  );
};
