import { useDocumentEditor, type Session } from '../useDocumentEditor';
import { clearWorkingCopy } from '../workingCopy';
import { localPhotoSource } from '../photos';
import { downloadPlanCopy, PlanEditor } from './PlanEditor';
import { RevisionList } from './RevisionList';
import { SaveBar } from './SaveBar';

interface LocalWorkspaceProps {
  session: Session;
  onClose: () => void;
}

/** A plan kept in a JSON file on this device, saved by hand – like the budget app. */
export const LocalWorkspace = ({ session, onClose }: LocalWorkspaceProps) => {
  const editor = useDocumentEditor(session);
  const { draft, document } = editor;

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

  return (
    <PlanEditor title={document.name} modeLabel="Lokal" plan={draft} photos={localPhotoSource} validation={editor.validation} onEdit={editor.edit}
      bar={<SaveBar editor={editor} />} invalidNote="Speichern geht erst, wenn alle Eingaben gültig sind:" onClose={close}
      more={(
        <>
          <section className="card">
            <h2>Lesbare Kopie</h2>
            <p className="muted">
              Nur der aktuelle Stand, ohne Versionen – z. B. um den Plan als Vorlage weiterzugeben.
            </p>
            <button type="button" className="button" onClick={() => void downloadPlanCopy(document.name, draft, localPhotoSource)}>Kopie herunterladen</button>
          </section>
          <RevisionList revisions={document.revisions} currentVersion={editor.latest.version}
            disabled={editor.busy || editor.isDirty} onRestore={editor.restore} onDownloadCopy={editor.downloadCopy} />
        </>
      )} />
  );
};
