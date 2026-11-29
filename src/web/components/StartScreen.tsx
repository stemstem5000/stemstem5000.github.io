import { useState, type FormEvent } from 'react';
import { createEmptyPlan, type FinancialPlan } from '../../domain';
import { InvalidDocumentError, latestRevision, parseDocument } from '../../storage/planDocument';
import { canOverwriteFiles, pickFileToOpen, readChosenFile, type OpenedFile } from '../fileAccess';
import { formatDateTime } from '../format';
import type { Session } from '../useDocumentEditor';
import { clearWorkingCopy, type WorkingCopy } from '../workingCopy';

interface StartScreenProps {
  workingCopy: WorkingCopy | undefined;
  onStart: (session: Session) => void;
  onCreateEmpty: (name: string, plan: FinancialPlan) => void;
  onStartWizard: (name: string) => void;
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
      const document = parseDocument(opened.content, opened.fileName, new Date());
      onStart({ document, target: opened.target, fileName: opened.fileName, savedToFile: true });
    } catch (e) {
      setError(describeError(e));
    }
  };

  const handle = (load: () => Promise<OpenedFile | undefined>) => void load().then(open, (e) => setError(describeError(e)));

  return (
    <section className="card start-card">
      <h2>Datei öffnen</h2>
      <p className="muted">Öffne die JSON-Datei eines Mandanten von deinem Gerät. Die Datei verlässt dein Gerät nicht.</p>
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

const NewClientCard = ({ onCreateEmpty, onStartWizard }: Pick<StartScreenProps, 'onCreateEmpty' | 'onStartWizard'>) => {
  const [name, setName] = useState('');
  const hasName = name.trim() !== '';

  const startWizard = (event: FormEvent) => {
    event.preventDefault();
    onStartWizard(name.trim());
  };

  return (
    <form className="card start-card" onSubmit={startWizard}>
      <h2>Neuer Mandant</h2>
      <p className="muted">
        Der Assistent fragt Schritt für Schritt alle Angaben ab. Beim ersten Speichern legst du die Datei an.
      </p>
      <label className="field">
        <span className="field__label">Name</span>
        <input value={name} onChange={(e) => setName(e.target.value)} placeholder="z. B. Anna" maxLength={100} />
      </label>
      <div className="button-row">
        <button type="submit" className="button button--primary" disabled={!hasName}>Mit Assistent starten</button>
        <button type="button" className="button button--ghost" disabled={!hasName}
          onClick={() => onCreateEmpty(name.trim(), createEmptyPlan(new Date().getFullYear()))}>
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

/** Entry point: open a client's file, create a new client or resume unsaved work. */
export const StartScreen = ({ workingCopy, onStart, onCreateEmpty, onStartWizard }: StartScreenProps) => {
  const [resumable, setResumable] = useState(workingCopy);

  return (
    <main className="app">
      <header className="header"><h1>Finanzplan</h1></header>
      <div className="start-grid">
        {resumable && <ResumeCard workingCopy={resumable} onStart={onStart} onDiscard={() => setResumable(undefined)} />}
        <OpenFileCard onStart={onStart} />
        <NewClientCard onCreateEmpty={onCreateEmpty} onStartWizard={onStartWizard} />
      </div>
      <p className="muted privacy-note">
        Diese Website speichert nichts auf einem Server. Deine Daten liegen in der JSON-Datei, die du öffnest und speicherst,
        und als Zwischenstand im Speicher dieses Browsers.
      </p>
      <p className="muted privacy-note">
        Die Berechnungen sind vereinfachte Modellrechnungen auf Basis deiner Annahmen – keine Finanz-, Steuer- oder
        Vorsorgeberatung. Tatsächliche Renditen, Renten und Inflation können stark abweichen.
      </p>
    </main>
  );
};
