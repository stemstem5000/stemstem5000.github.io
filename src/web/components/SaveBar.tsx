import { useState } from 'react';
import type { PlanEditor } from '../usePlanEditor';

const errorMessage = (editor: PlanEditor): string | undefined => {
  const { error } = editor;
  if (!error) return undefined;
  switch (error.kind) {
    case 'conflict':
      return `Der Plan wurde inzwischen geändert (Version ${error.currentVersion}). Bitte neu laden.`;
    case 'validation':
      return `Server hat ungültige Daten abgelehnt: ${error.issues.map((i) => i.message).join(', ')}`;
    case 'other':
      return `Fehler: ${error.message}`;
  }
};

export const SaveBar = ({ editor }: { editor: PlanEditor }) => {
  const [note, setNote] = useState('');
  const isValid = editor.validation?.ok ?? false;
  const message = errorMessage(editor);

  const save = () => {
    editor.save(note);
    setNote('');
  };

  const discard = () => {
    editor.discard();
    setNote('');
  };

  return (
    <div className="savebar">
      <span className="savebar__status">
        {editor.saved && `Version ${editor.saved.version}`}
        {editor.isDirty && ' · ungespeicherte Änderungen'}
        {!isValid && ' · Eingaben ungültig'}
      </span>
      {message && <span className="savebar__error" role="alert">{message}</span>}
      {editor.error?.kind === 'conflict' && (
        <button type="button" className="button" onClick={() => void editor.reload()}>Neu laden</button>
      )}
      <input className="savebar__note" placeholder="Notiz zur Änderung (optional)" value={note}
        onChange={(e) => setNote(e.target.value)} disabled={!editor.isDirty} maxLength={200} />
      <button type="button" className="button button--ghost" disabled={!editor.isDirty || editor.busy} onClick={discard}>
        Verwerfen
      </button>
      <button type="button" className="button button--primary" disabled={!editor.isDirty || !isValid || editor.busy} onClick={save}>
        Speichern
      </button>
    </div>
  );
};
