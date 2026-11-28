import { useState, type FormEvent } from 'react';
import { ImportError, createEmptyBudget, importFinanzflussLink } from '../../domain';
import { InvalidDocumentError, createDocument, fileNameFor, latestRevision, parseDocument } from '../../storage/budgetDocument';
import { canOverwriteFiles, pickFileToOpen, readChosenFile, type OpenedFile } from '../fileAccess';
import { formatDateTime } from '../format';
import type { Session } from '../useDocumentEditor';
import { clearWorkingCopy, type WorkingCopy } from '../workingCopy';

interface StartScreenProps {
  workingCopy: WorkingCopy | undefined;
  onStart: (session: Session) => void;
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
      <h2>Budget öffnen</h2>
      <p className="muted">Öffne deine Budget-Datei (JSON) von deinem Gerät. Die Datei verlässt dein Gerät nicht.</p>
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

const NewBudgetCard = ({ onStart }: Pick<StartScreenProps, 'onStart'>) => {
  const [name, setName] = useState('');
  const [link, setLink] = useState('');
  const [error, setError] = useState<string>();

  const create = (event: FormEvent) => {
    event.preventDefault();
    setError(undefined);
    try {
      const fromLink = link.trim() !== '';
      const budget = fromLink ? importFinanzflussLink(link) : createEmptyBudget();
      const document = createDocument(name, budget, fromLink ? 'Importiert aus Finanzfluss-Link' : 'Neues Budget', new Date());
      onStart({ document, fileName: fileNameFor(document), savedToFile: false });
    } catch (e) {
      setError(e instanceof ImportError ? e.message : String(e));
    }
  };

  return (
    <form className="card start-card" onSubmit={create}>
      <h2>Neues Budget</h2>
      <p className="muted">Startet leer. Beim ersten Speichern legst du die Datei an.</p>
      <label className="field">
        <span className="field__label">Name</span>
        <input value={name} onChange={(e) => setName(e.target.value)} placeholder="z. B. Budget 2027" maxLength={100} />
      </label>
      <label className="field">
        <span className="field__label">Finanzfluss-Link übernehmen (optional)</span>
        <textarea rows={3} value={link} onChange={(e) => setLink(e.target.value)}
          placeholder="https://www.finanzfluss.de/rechner/flussdiagramm/?i=…&c=…" />
        <span className="field__hint">Der Link wird nur hier im Browser ausgelesen, nichts wird abgerufen.</span>
      </label>
      {error && <p className="banner banner--error" role="alert">{error}</p>}
      <button type="submit" className="button button--primary" disabled={name.trim() === ''}>Anlegen</button>
    </form>
  );
};

const ResumeCard = ({ workingCopy, onStart, onDiscard }: { workingCopy: WorkingCopy; onStart: StartScreenProps['onStart']; onDiscard: () => void }) => {
  const { document, fileName, savedToFile, draft } = workingCopy;
  const latest = latestRevision(document);
  const unsaved = !savedToFile || JSON.stringify(draft) !== JSON.stringify(latest.budget);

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

/** Entry point: open a budget file, create a new budget or resume unsaved work. */
export const StartScreen = ({ workingCopy, onStart }: StartScreenProps) => {
  const [resumable, setResumable] = useState(workingCopy);

  return (
    <main className="app">
      <header className="header"><h1>Budget</h1></header>
      <div className="start-grid">
        {resumable && <ResumeCard workingCopy={resumable} onStart={onStart} onDiscard={() => setResumable(undefined)} />}
        <OpenFileCard onStart={onStart} />
        <NewBudgetCard onStart={onStart} />
      </div>
      <p className="muted privacy-note">
        Diese Website speichert nichts auf einem Server. Deine Daten liegen in der JSON-Datei, die du öffnest und speicherst,
        und als Zwischenstand im Speicher dieses Browsers.
      </p>
    </main>
  );
};
