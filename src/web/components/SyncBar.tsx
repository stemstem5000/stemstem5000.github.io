import { formatDateTime } from '../format';
import type { HouseholdEditor } from '../useHousehold';

const statusText = (editor: HouseholdEditor): string => {
  switch (editor.status) {
    case 'saving':
      return 'Speichert …';
    case 'pending':
      return 'Änderungen werden gleich gespeichert …';
    case 'invalid':
      return 'Nicht gespeichert: Eingaben unvollständig';
    case 'error':
      return 'Nicht gespeichert';
    case 'saved':
      return editor.synced.savedAt ? `Gespeichert · ${formatDateTime(editor.synced.savedAt)}` : 'Gespeichert';
  }
};

/** Whether everything is saved and shared, plus messages about changes from other devices. */
export const SyncBar = ({ editor }: { editor: HouseholdEditor }) => (
  <>
    <div className={`savebar savebar--${editor.status}`} role="status">
      <span className="savebar__dot" aria-hidden="true" />
      <span className="savebar__status">{statusText(editor)}</span>
      <button type="button" className="button button--ghost" onClick={editor.refresh} disabled={editor.status !== 'saved'}
        title="Nach Änderungen von anderen Geräten schauen">
        Aktualisieren
      </button>
    </div>
    {editor.error && (
      <div className="banner banner--error" role="alert">
        <p>{editor.error}</p>
        <button type="button" className="button" onClick={editor.saveNow}>Erneut versuchen</button>
      </div>
    )}
    {editor.notice && (
      <p className="banner" role="status">
        {editor.notice}{' '}
        <button type="button" className="link-button" onClick={editor.dismissNotice}>OK</button>
      </p>
    )}
  </>
);
