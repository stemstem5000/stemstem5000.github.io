import { useState } from 'react';
import { latestRevision } from '../../storage/budgetDocument';
import { formatDateTime } from '../format';
import type { DocumentEditor } from '../useDocumentEditor';

const fileStatus = (editor: DocumentEditor): string => {
  if (!editor.savedToFile) return `nicht in Datei gespeichert`;
  return editor.overwritesInPlace ? `gespeichert in «${editor.fileName}»` : `gespeichert als «${editor.fileName}»`;
};

const ProblemBanner = ({ editor }: { editor: DocumentEditor }) => {
  const { problem } = editor;
  if (!problem) return null;

  if (problem.kind === 'conflict') {
    const onDisk = latestRevision(problem.onDisk);
    return (
      <div className="banner banner--error" role="alert">
        <p>
          «{editor.fileName}» wurde inzwischen anderswo geändert (Version {onDisk.version} vom{' '}
          {formatDateTime(onDisk.savedAt)}). Deine Version wurde nicht geschrieben.
        </p>
        <div className="button-row">
          <button type="button" className="button" onClick={() => editor.reloadFromDisk(problem.onDisk)}>
            Datei laden (eigene Änderungen verwerfen)
          </button>
          <button type="button" className="button button--ghost" onClick={editor.overwriteDisk}>
            Trotzdem überschreiben
          </button>
        </div>
      </div>
    );
  }

  const message = problem.kind === 'cancelled'
    ? 'Speichern abgebrochen – die Version ist angelegt, aber noch nicht in einer Datei.'
    : `Speichern fehlgeschlagen: ${problem.message}`;
  return (
    <div className="banner banner--error" role="alert">
      <p>{message}</p>
      <button type="button" className="button" onClick={editor.saveAgain}>Erneut speichern</button>
    </div>
  );
};

export const SaveBar = ({ editor }: { editor: DocumentEditor }) => {
  const [note, setNote] = useState('');
  const isValid = editor.validation.ok;

  const save = () => {
    editor.save(note);
    setNote('');
  };

  const discard = () => {
    editor.discard();
    setNote('');
  };

  return (
    <>
      <div className="savebar">
        <span className="savebar__status">
          Version {editor.latest.version} · {fileStatus(editor)}
          {editor.isDirty && ' · ungespeicherte Änderungen'}
          {!isValid && ' · Eingaben ungültig'}
        </span>
        <input className="savebar__note" placeholder="Notiz zur Änderung (optional)" value={note}
          onChange={(e) => setNote(e.target.value)} disabled={!editor.isDirty} maxLength={200} />
        <button type="button" className="button button--ghost" disabled={!editor.isDirty || editor.busy} onClick={discard}>
          Verwerfen
        </button>
        {!editor.isDirty && !editor.savedToFile && !editor.problem ? (
          <button type="button" className="button button--primary" disabled={editor.busy} onClick={editor.saveAgain}>
            In Datei speichern
          </button>
        ) : (
          <button type="button" className="button button--primary" disabled={!editor.isDirty || !isValid || editor.busy} onClick={save}>
            Speichern
          </button>
        )}
      </div>
      <ProblemBanner editor={editor} />
    </>
  );
};
