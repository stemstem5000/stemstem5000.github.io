import { useEffect, useState } from 'react';
import { localToday, type MealPlan, type ValidationIssue } from '../../domain';
import type { DataStore } from '../../storage/github';
import type { Household, Synced } from '../../storage/householdSync';
import { inviteLink, type DeviceAccess } from '../device';
import { useHousehold } from '../useHousehold';
import { MealList } from './MealList';
import { PlanView } from './PlanView';
import { SettingsForm } from './SettingsForm';
import { SyncBar } from './SyncBar';
import { VersionList } from './VersionList';

const TABS = [
  { id: 'plan', label: 'Plan' },
  { id: 'meals', label: 'Gerichte' },
  { id: 'settings', label: 'Einstellungen' },
  { id: 'more', label: 'Mehr' },
] as const;

type TabId = (typeof TABS)[number]['id'];

interface WorkspaceProps {
  store: DataStore;
  access: DeviceAccess;
  label: string;
  household: Household;
  initial: Synced;
  onLeave: () => void;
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

const download = (fileName: string, content: string) => {
  const url = URL.createObjectURL(new Blob([content], { type: 'application/json' }));
  Object.assign(document.createElement('a'), { href: url, download: fileName }).click();
  setTimeout(() => URL.revokeObjectURL(url), 1000);
};

const DeviceCard = ({ access, label, plan, onLeave }: { access: DeviceAccess; label: string; plan: MealPlan; onLeave: () => void }) => {
  const [showLink, setShowLink] = useState(false);
  const [copied, setCopied] = useState(false);
  const link = inviteLink(access);

  const copy = () => void navigator.clipboard.writeText(link).then(() => setCopied(true), () => setShowLink(true));

  return (
    <section className="card stack">
      <div>
        <h2>Weitere Person im Haushalt</h2>
        <p className="muted">
          Schicke diesen Link an jemanden aus eurem Haushalt (z. B. per Signal oder Threema). Er enthält den Zugangsschlüssel;
          die Passphrase sagst du ihr separat. Auf dem iPhone in der App vom Home-Bildschirm: Link unter «Einladung einfügen» einfügen.
        </p>
        <div className="button-row">
          <button type="button" className="button" onClick={copy}>{copied ? 'Kopiert ✓' : 'Einladungslink kopieren'}</button>
          <button type="button" className="button button--ghost" onClick={() => setShowLink((v) => !v)}>{showLink ? 'Verbergen' : 'Anzeigen'}</button>
        </div>
        {showLink && <textarea className="invite-link" readOnly rows={3} value={link} onFocus={(e) => e.target.select()} />}
      </div>
      <div>
        <h2>Sicherungskopie</h2>
        <p className="muted">Lädt den aktuellen Plan als unverschlüsselte JSON-Datei herunter.</p>
        <button type="button" className="button"
          onClick={() => download(`${label}.json`, `${JSON.stringify({ format: 'meal-plan-export', exportedAt: new Date().toISOString(), plan }, null, 2)}\n`)}>
          Kopie herunterladen
        </button>
      </div>
      <div>
        <h2>Dieses Gerät</h2>
        <p className="muted">Abmelden entfernt Zugangsschlüssel und Passphrase von diesem Gerät. Der Plan bleibt erhalten.</p>
        <button type="button" className="button button--ghost button--danger"
          onClick={() => window.confirm('Auf diesem Gerät abmelden? Zum erneuten Anmelden brauchst du den Einladungslink und die Passphrase.') && onLeave()}>
          Auf diesem Gerät abmelden
        </button>
      </div>
    </section>
  );
};

/** Everything for one household: plan, meals, settings, versions and this device. */
export const Workspace = ({ store, access, label, household, initial, onLeave }: WorkspaceProps) => {
  const editor = useHousehold(store, household, initial);
  const today = useToday();
  const [tab, setTab] = useState<TabId>(() => (initial.plan.meals.length === 0 ? 'meals' : 'plan'));
  const { draft, validation } = editor;
  const issues = validation.ok ? [] : validation.issues;

  return (
    <main className="app">
      <header className="header">
        <div className="header__title"><h1>{label}</h1></div>
        <nav className="tabs" role="tablist">
          {TABS.map((t) => (
            <button key={t.id} type="button" role="tab" aria-selected={tab === t.id}
              className={`tab${tab === t.id ? ' tab--active' : ''}`} onClick={() => setTab(t.id)}>
              {t.label}
            </button>
          ))}
        </nav>
      </header>
      <SyncBar editor={editor} />
      {issues.length > 0 && (
        <div className="banner" role="status">
          <p>Gespeichert wird erst, wenn alle Eingaben gültig sind:</p>
          <ul className="issues">
            {issues.slice(0, 5).map((issue) => <li key={`${issue.path}|${issue.message}`}>{describeIssue(draft, issue)}</li>)}
          </ul>
        </div>
      )}

      {tab === 'plan' && <PlanView plan={draft} today={today} onEdit={editor.edit} onGoToMeals={() => setTab('meals')} />}
      {tab === 'meals' && <MealList plan={draft} today={today} issues={issues} onEdit={editor.edit} />}
      {tab === 'settings' && <SettingsForm plan={draft} issues={issues} onEdit={editor.edit} />}
      {tab === 'more' && (
        <div className="stack">
          <VersionList store={store} household={household} currentSha={editor.synced.sha}
            disabled={editor.status !== 'saved'} onRestore={editor.replace} />
          <DeviceCard access={access} label={label} plan={draft} onLeave={onLeave} />
        </div>
      )}
    </main>
  );
};
