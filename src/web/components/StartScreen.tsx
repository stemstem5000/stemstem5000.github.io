import { useState, type FormEvent } from 'react';
import { createEmptyPlan, createExamplePlan, type MealPlan } from '../../domain';
import { InvalidDocumentError, latestRevision, parseDocument } from '../../storage/planDocument';
import { canOverwriteFiles, pickFileToOpen, readChosenFile, type OpenedFile } from '../fileAccess';
import { formatDateTime } from '../format';
import type { Session } from '../useDocumentEditor';
import { clearWorkingCopy, type WorkingCopy } from '../workingCopy';

interface StartScreenProps {
  workingCopy: WorkingCopy | undefined;
  onStart: (session: Session) => void;
  onCreate: (name: string, plan: MealPlan) => void;
}

const describeError = (error: unknown): string =>
  error instanceof InvalidDocumentError
    ? `Die Datei ist ungültig: ${error.issues.slice(0, 3).map((i) => `${i.path || 'Datei'}: ${i.message}`).join('; ')}`
    : `Die Datei konnte nicht geöffnet werden: ${String(error)}`;

const OpenFileCard = ({ onStart }: Pick<StartScreenProps, 'onStart'>) => {
  const [error, setError] = useState<string>();

  const open = (opened: OpenedFile | undefined) => {
    if (opened === undefined) return;
    setError(undefined);
    try {
      const document = parseDocument(opened.content);
      onStart({ document, target: opened.target, fileName: opened.fileName, savedToFile: true });
    } catch (e) {
      setError(describeError(e));
    }
  };

  const handle = (load: () => Promise<OpenedFile | undefined>) => void load().then(open, (e) => setError(describeError(e)));

  return (
    <section className="card start-card">
      <h2>Plan öffnen</h2>
      <p className="muted">Öffne eure Plan-Datei (JSON) von deinem Gerät. Die Datei verlässt dein Gerät nicht.</p>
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

const NewPlanCard = ({ onCreate }: Pick<StartScreenProps, 'onCreate'>) => {
  const [name, setName] = useState('');
  const hasName = name.trim() !== '';

  const createWithExamples = (event: FormEvent) => {
    event.preventDefault();
    onCreate(name.trim(), createExamplePlan());
  };

  return (
    <form className="card start-card" onSubmit={createWithExamples}>
      <h2>Neuer Plan</h2>
      <p className="muted">
        Erfasst euer Repertoire an Gerichten, und die App schlägt einen Plan für die nächsten Tage vor,
        den ihr anpassen könnt. Beim ersten Speichern legst du die Datei an.
      </p>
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

const ResumeCard = ({ workingCopy, onStart, onDiscard }: { workingCopy: WorkingCopy; onStart: StartScreenProps['onStart']; onDiscard: () => void }) => {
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
        <button type="button" className="button button--primary"
          onClick={() => onStart({ document, fileName, savedToFile, draft })}>
          Fortsetzen
        </button>
        <button type="button" className="button button--ghost" onClick={discard}>Verwerfen</button>
      </div>
    </section>
  );
};

/** Entry point: open a plan file, create a new plan or resume unsaved work. */
export const StartScreen = ({ workingCopy, onStart, onCreate }: StartScreenProps) => {
  const [resumable, setResumable] = useState(workingCopy);

  return (
    <main className="app">
      <header className="header"><h1>Mahlzeitenplan</h1></header>
      <div className="start-grid">
        {resumable && <ResumeCard workingCopy={resumable} onStart={onStart} onDiscard={() => setResumable(undefined)} />}
        <OpenFileCard onStart={onStart} />
        <NewPlanCard onCreate={onCreate} />
      </div>
      <p className="muted privacy-note">
        Diese Website speichert nichts auf einem Server. Eure Daten liegen in der JSON-Datei, die du öffnest und speicherst,
        und als Zwischenstand im Speicher dieses Browsers.
      </p>
    </main>
  );
};
