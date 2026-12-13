import { useCallback, useEffect, useMemo, useState, type ReactNode } from 'react';
import { localToday, type MealPlan, type ValidationIssue, type ValidationResult } from '../../domain';
import { collectPhotos, PhotoContext, type PhotoSource } from '../photos';
import { StepDoneContext } from '../steps';
import { MealList } from './MealList';
import { PlanView } from './PlanView';
import { SettingsForm } from './SettingsForm';

/**
 * Everything both storage modes share: header with tabs, the list of invalid
 * inputs and the tabs for plan, meals and settings. The mode adds its status
 * bar and the content of the «Mehr» tab (versions, sharing, file).
 */

const TABS = [
  { id: 'plan', label: 'Plan' },
  { id: 'meals', label: 'Gerichte' },
  { id: 'settings', label: 'Einstellungen' },
  { id: 'more', label: 'Mehr' },
] as const;

type TabId = (typeof TABS)[number]['id'];

/** Turns «meals.3.name» into «Gerichte › Lasagne › Name» so issues can be found. */
const describeIssue = (plan: MealPlan, issue: ValidationIssue): string => {
  const [section, index, field] = issue.path.split('.');
  const position = Number(index);
  if (section === 'meals') {
    const name = plan.meals[position]?.name || `Gericht ${position + 1}`;
    return `Gerichte › ${name}${field ? ` › ${field === 'name' ? 'Name' : field}` : ''}: ${issue.message}`;
  }
  if (section === 'settings') return `Einstellungen: ${issue.message}`;
  if (section === 'entries') return `Plan: ${issue.message}`;
  return issue.message;
};

/** Today, updated when the date changes while the page is open (e.g. on a phone left open overnight). */
const useToday = () => {
  const [today, setToday] = useState(localToday);
  useEffect(() => {
    const update = () => setToday(localToday());
    const timer = window.setInterval(update, 60_000);
    document.addEventListener('visibilitychange', update);
    return () => {
      window.clearInterval(timer);
      document.removeEventListener('visibilitychange', update);
    };
  }, []);
  return today;
};

/** Downloads a readable copy of the plan with its photos, e.g. as a backup or to move it to the other mode. */
export const downloadPlanCopy = async (name: string, plan: MealPlan, source: PhotoSource): Promise<void> => {
  const photoIds = plan.meals.flatMap((meal) => (meal.photoId ? [meal.photoId] : []));
  const photos = await collectPhotos(source, photoIds);
  const content = `${JSON.stringify({ format: 'meal-plan-export', exportedAt: new Date().toISOString(), name, plan, photos }, null, 2)}\n`;
  const url = URL.createObjectURL(new Blob([content], { type: 'application/json' }));
  Object.assign(document.createElement('a'), { href: url, download: `${name.replace(/[\\/:*?"<>|]/g, '-')}.json` }).click();
  setTimeout(() => URL.revokeObjectURL(url), 1000);
};

interface PlanEditorProps {
  title: string;
  /** Small label next to the title, e.g. «Lokal» or «Gemeinsam». */
  modeLabel: string;
  plan: MealPlan;
  /** Where this mode keeps the photos of the meals. */
  photos: PhotoSource;
  validation: ValidationResult;
  onEdit: (change: (plan: MealPlan) => MealPlan) => void;
  /** Status bar of the mode: saving, conflicts, notices. */
  bar: ReactNode;
  /** What is invalid and when it is saved. */
  invalidNote: string;
  /** Content of the «Mehr» tab. */
  more: ReactNode;
  /** Back to the start page, if the mode offers it. */
  onClose?: (() => void) | undefined;
  /** A step of editing is finished (see StepDoneContext). */
  onStepDone?: (() => void) | undefined;
}

export const PlanEditor = ({ title, modeLabel, plan, photos, validation, onEdit, bar, invalidNote, more, onClose, onStepDone }: PlanEditorProps) => {
  const today = useToday();
  const stepDone = useMemo(() => onStepDone ?? (() => undefined), [onStepDone]);
  /** Clicks in the plan and changes of the settings are steps of their own. */
  const editAsStep = useCallback((change: (plan: MealPlan) => MealPlan) => {
    onEdit(change);
    stepDone();
  }, [onEdit, stepDone]);
  const [tab, setTab] = useState<TabId>(() => (plan.meals.length === 0 ? 'meals' : 'plan'));
  const issues = validation.ok ? [] : validation.issues;

  return (
    <PhotoContext.Provider value={photos}>
    <StepDoneContext.Provider value={stepDone}>
    <main className="app">
      <header className="header">
        <div className="header__title">
          {onClose && <button type="button" className="button button--ghost" onClick={onClose}>← Start</button>}
          <h1>{title}</h1>
          <span className="tag">{modeLabel}</span>
        </div>
        <nav className="tabs" role="tablist">
          {TABS.map((t) => (
            <button key={t.id} type="button" role="tab" aria-selected={tab === t.id}
              className={`tab${tab === t.id ? ' tab--active' : ''}`} onClick={() => setTab(t.id)}>
              {t.label}
            </button>
          ))}
        </nav>
      </header>
      {bar}
      {issues.length > 0 && (
        <div className="banner" role="status">
          <p>{invalidNote}</p>
          <ul className="issues">
            {issues.slice(0, 5).map((issue) => <li key={`${issue.path}|${issue.message}`}>{describeIssue(plan, issue)}</li>)}
          </ul>
        </div>
      )}

      {tab === 'plan' && <PlanView plan={plan} today={today} onEdit={editAsStep} onGoToMeals={() => setTab('meals')} />}
      {tab === 'meals' && <MealList plan={plan} today={today} issues={issues} onEdit={onEdit} />}
      {tab === 'settings' && <SettingsForm plan={plan} issues={issues} onEdit={editAsStep} />}
      {tab === 'more' && <div className="stack">{more}</div>}
    </main>
    </StepDoneContext.Provider>
    </PhotoContext.Provider>
  );
};
