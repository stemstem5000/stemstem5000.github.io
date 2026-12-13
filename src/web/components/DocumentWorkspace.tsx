import { useEffect, useState } from 'react';
import { localToday, type MealPlan, type ValidationIssue } from '../../domain';
import { useDocumentEditor, type Session } from '../useDocumentEditor';
import { clearWorkingCopy } from '../workingCopy';
import { MealList } from './MealList';
import { PlanView } from './PlanView';
import { RevisionList } from './RevisionList';
import { SaveBar } from './SaveBar';
import { SettingsForm } from './SettingsForm';

const TABS = [
  { id: 'plan', label: 'Plan' },
  { id: 'meals', label: 'Gerichte' },
  { id: 'settings', label: 'Einstellungen' },
  { id: 'revisions', label: 'Versionen' },
] as const;

type TabId = (typeof TABS)[number]['id'];

interface DocumentWorkspaceProps {
  session: Session;
  onClose: () => void;
}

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

/** Everything for one plan file: plan, meals, settings and versions. */
export const DocumentWorkspace = ({ session, onClose }: DocumentWorkspaceProps) => {
  const editor = useDocumentEditor(session);
  const today = useToday();
  const [tab, setTab] = useState<TabId>(() => (editor.draft.meals.length === 0 ? 'meals' : 'plan'));
  const { draft, validation, document } = editor;

  const close = () => {
    const message = 'Es gibt Änderungen, die noch nicht in der Datei gespeichert sind. Trotzdem schliessen? '
      + 'Sie bleiben als Zwischenstand in diesem Browser erhalten.';
    if (!editor.hasUnsavedWork) {
      clearWorkingCopy(); // everything is in the file; nothing to resume
      onClose();
    } else if (window.confirm(message)) {
      onClose(); // the working copy keeps the unsaved changes
    }
  };

  const issues = validation.ok ? [] : validation.issues;

  return (
    <main className="app">
      <header className="header">
        <div className="header__title">
          <button type="button" className="button button--ghost" onClick={close}>← Schliessen</button>
          <h1>{document.name}</h1>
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
      <SaveBar editor={editor} />
      {issues.length > 0 && (
        <div className="banner" role="status">
          <p>Speichern geht erst, wenn alle Eingaben gültig sind:</p>
          <ul className="issues">
            {issues.slice(0, 5).map((issue) => <li key={`${issue.path}|${issue.message}`}>{describeIssue(draft, issue)}</li>)}
          </ul>
        </div>
      )}

      {tab === 'plan' && <PlanView plan={draft} today={today} onEdit={editor.edit} onGoToMeals={() => setTab('meals')} />}
      {tab === 'meals' && <MealList plan={draft} today={today} issues={issues} onEdit={editor.edit} />}
      {tab === 'settings' && <SettingsForm plan={draft} issues={issues} onEdit={editor.edit} />}
      {tab === 'revisions' && (
        <RevisionList revisions={document.revisions} currentVersion={editor.latest.version}
          disabled={editor.busy || editor.isDirty} onRestore={editor.restore} onDownloadCopy={editor.downloadCopy} />
      )}
    </main>
  );
};
