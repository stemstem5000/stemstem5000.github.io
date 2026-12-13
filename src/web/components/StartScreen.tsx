import { useState, type FormEvent } from 'react';
import { createEmptyPlan, createExamplePlan, validateMealPlan, type MealPlan } from '../../domain';
import { createDocument, InvalidDocumentError, latestRevision, parseDocument, type PlanDocument } from '../../storage/planDocument';
import { isPhotoDataUrl } from '../../storage/photos';
import { parseInvite, type DeviceAccess } from '../device';
import { canOverwriteFiles, pickFileToOpen, readChosenFile, type OpenedFile } from '../fileAccess';
import { formatDateTime } from '../format';
import { cachePhotos } from '../photos';
import type { Session } from '../useDocumentEditor';
import { clearWorkingCopy, type WorkingCopy } from '../workingCopy';

/**
 * Entry point with both modes: a local plan in a file on this device (like
 * the budget app), or a shared, encrypted plan in the GitHub data repository.
 */

interface StartScreenProps {
  workingCopy: WorkingCopy | undefined;
  /** The shared household this device is logged in to, if any. */
  sharedAccess: DeviceAccess | undefined;
  onStartLocal: (session: Session) => void;
  onCreateLocal: (name: string, plan: MealPlan) => void;
  onOpenShared: () => void;
  onJoin: (access: DeviceAccess) => void;
}

const describeError = (error: unknown): string =>
  error instanceof InvalidDocumentError
    ? `Die Datei ist ungültig: ${error.issues.slice(0, 3).map((i) => `${i.path || 'Datei'}: ${i.message}`).join('; ')}`
    : `Die Datei konnte nicht geöffnet werden: ${error instanceof Error ? error.message : String(error)}`;

/**
 * A plan file of the local mode, or a copy downloaded from either mode
 * («Kopie herunterladen»), which becomes a new local plan.
 */
const readPlanFile = (opened: OpenedFile): { document: PlanDocument; isCopy: boolean } => {
  const raw = (() => {
    try {
      return JSON.parse(opened.content) as { format?: unknown; name?: unknown; plan?: unknown; photos?: unknown };
    } catch {
      return undefined;
    }
  })();
  if (raw?.format === 'meal-plan-export') {
    const plan = validateMealPlan(raw.plan);
    if (!plan.ok) throw new InvalidDocumentError(plan.issues);
    const name = typeof raw.name === 'string' && raw.name.trim() ? raw.name : opened.fileName.replace(/\.json$/i, '');
    const photos = typeof raw.photos === 'object' && raw.photos !== null
      ? Object.fromEntries(Object.entries(raw.photos).filter(([, value]) => isPhotoDataUrl(value)) as [string, string][])
      : {};
    return { document: { ...createDocument(name, plan.plan, 'Aus Kopie übernommen', new Date()), photos }, isCopy: true };
  }
  return { document: parseDocument(opened.content), isCopy: false };
};

const OpenFileCard = ({ onStart }: { onStart: StartScreenProps['onStartLocal'] }) => {
  const [error, setError] = useState<string>();

  const open = (opened: OpenedFile | undefined) => {
    if (opened === undefined) return;
    setError(undefined);
    try {
      const { document, isCopy } = readPlanFile(opened);
      // The photos go to this device's photo store until the file is saved again.
      void cachePhotos(document.photos).then(() => onStart(isCopy
        ? { document, fileName: `${document.name}.json`, savedToFile: false }
        : { document, target: opened.target, fileName: opened.fileName, savedToFile: true }));
    } catch (e) {
      setError(describeError(e));
    }
  };

  const handle = (load: () => Promise<OpenedFile | undefined>) => void load().then(open, (e: unknown) => setError(describeError(e)));

  return (
    <section className="card start-card">
      <h2>Plan-Datei öffnen</h2>
      <p className="muted">Eure Plan-Datei (JSON) oder eine heruntergeladene Kopie. Die Datei verlässt dein Gerät nicht.</p>
      {canOverwriteFiles() ? (
        <button type="button" className="button button--primary" onClick={() => handle(pickFileToOpen)}>Datei wählen …</button>
      ) : (
        <label className="button button--primary file-button">
          Datei wählen …
          <input type="file" accept="application/json,.json" className="visually-hidden"
            onChange={(e) => {
              const file = e.target.files?.[0];
              e.target.value = '';
              if (file) handle(() => readChosenFile(file));
            }} />
        </label>
      )}
      {error && <p className="banner banner--error" role="alert">{error}</p>}
    </section>
  );
};

const NewPlanCard = ({ onCreate }: { onCreate: StartScreenProps['onCreateLocal'] }) => {
  const [name, setName] = useState('');
  const hasName = name.trim() !== '';

  const createWithExamples = (event: FormEvent) => {
    event.preventDefault();
    onCreate(name.trim(), createExamplePlan());
  };

  return (
    <form className="card start-card" onSubmit={createWithExamples}>
      <h2>Neuer lokaler Plan</h2>
      <p className="muted">Beim ersten Speichern legst du die Datei an.</p>
      <label className="field">
        <span className="field__label">Name</span>
        <input value={name} onChange={(e) => setName(e.target.value)} placeholder="z. B. Unser Essen" maxLength={100} />
      </label>
      <div className="button-row">
        <button type="submit" className="button button--primary" disabled={!hasName}>Mit Beispielgerichten</button>
        <button type="button" className="button button--ghost" disabled={!hasName} onClick={() => onCreate(name.trim(), createEmptyPlan())}>
          Leer anlegen
        </button>
      </div>
    </form>
  );
};

const ResumeCard = ({ workingCopy, onStart, onDiscard }: { workingCopy: WorkingCopy; onStart: StartScreenProps['onStartLocal']; onDiscard: () => void }) => {
  const { document, fileName, savedToFile, draft } = workingCopy;
  const latest = latestRevision(document);
  const unsaved = !savedToFile || JSON.stringify(draft) !== JSON.stringify(latest.plan);

  const discard = () => {
    if (unsaved && !window.confirm(`Ungespeicherte Änderungen an «${document.name}» verwerfen?`)) return;
    clearWorkingCopy();
    onDiscard();
  };

  return (
    <section className="card start-card start-card--resume">
      <h2>Weiterarbeiten</h2>
      <p>
        <strong>{document.name}</strong>
        <span className="muted"> · Version {latest.version} vom {formatDateTime(latest.savedAt)}</span>
      </p>
      {unsaved && <p className="banner">Enthält Änderungen, die noch nicht in «{fileName}» gespeichert sind.</p>}
      <div className="button-row">
        <button type="button" className="button button--primary" onClick={() => onStart({ document, fileName, savedToFile, draft })}>
          Fortsetzen
        </button>
        <button type="button" className="button button--ghost" onClick={discard}>Verwerfen</button>
      </div>
    </section>
  );
};

const SharedCard = ({ sharedAccess, onOpenShared, onJoin }: Pick<StartScreenProps, 'sharedAccess' | 'onOpenShared' | 'onJoin'>) => {
  const [text, setText] = useState('');
  const [error, setError] = useState<string>();

  if (sharedAccess) {
    return (
      <section className="card start-card start-card--resume">
        <h2>Gemeinsamer Plan</h2>
        <p className="muted">Dieses Gerät ist bei einem gemeinsamen Haushalt angemeldet.</p>
        <button type="button" className="button button--primary" onClick={onOpenShared}>Öffnen</button>
      </section>
    );
  }

  const submit = (event: FormEvent) => {
    event.preventDefault();
    const access = parseInvite(text);
    if (access) onJoin(access);
    else setError('Das ist kein gültiger Einladungslink.');
  };

  return (
    <form className="card start-card" onSubmit={submit}>
      <h2>Einladung einfügen</h2>
      <p className="muted">
        Gemeinsame Pläne gibt es nur mit Einladung. Öffne den Link, den du bekommen hast, oder füge ihn hier ein –
        z. B. in der App auf dem Home-Bildschirm.
      </p>
      <label className="field">
        <span className="field__label">Einladungslink</span>
        <textarea rows={3} value={text} onChange={(e) => { setText(e.target.value); setError(undefined); }} spellCheck={false} />
      </label>
      <button type="submit" className="button button--primary" disabled={text.trim() === ''}>Weiter</button>
      {error && <p className="banner banner--error" role="alert">{error}</p>}
    </form>
  );
};

export const StartScreen = ({ workingCopy, sharedAccess, onStartLocal, onCreateLocal, onOpenShared, onJoin }: StartScreenProps) => {
  const [resumable, setResumable] = useState(workingCopy);

  return (
    <main className="app">
      <header className="header"><h1>Mahlzeitenplan</h1></header>

      <section className="mode">
        <div className="mode__intro">
          <h2>Gemeinsam</h2>
          <p className="muted">
            Ein Plan für alle Geräte eines Haushalts, automatisch abgeglichen. Verschlüsselt mit eurer Passphrase und
            gespeichert im privaten Daten-Repository.
          </p>
        </div>
        <div className="start-grid">
          <SharedCard sharedAccess={sharedAccess} onOpenShared={onOpenShared} onJoin={onJoin} />
        </div>
      </section>

      <section className="mode">
        <div className="mode__intro">
          <h2>Lokal</h2>
          <p className="muted">
            Ein Plan als JSON-Datei auf deinem Gerät, ohne Konto und ohne Server – du öffnest und speicherst die Datei selbst.
          </p>
        </div>
        <div className="start-grid">
          {resumable && <ResumeCard workingCopy={resumable} onStart={onStartLocal} onDiscard={() => setResumable(undefined)} />}
          <OpenFileCard onStart={onStartLocal} />
          <NewPlanCard onCreate={onCreateLocal} />
        </div>
      </section>
    </main>
  );
};
