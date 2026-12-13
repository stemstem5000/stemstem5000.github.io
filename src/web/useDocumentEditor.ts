import { useEffect, useMemo, useRef, useState } from 'react';
import { validateMealPlan, type MealPlan } from '../domain';
import {
  appendRevision,
  fileNameFor,
  isChangedElsewhere,
  latestRevision,
  parseDocument,
  referencedPhotoIds,
  restoreRevision,
  serializeDocument,
  type PlanDocument,
} from '../storage/planDocument';
import { chooseSaveTarget, deliverFile, isAbortError, type FileTarget } from './fileAccess';
import { cachedPhotos, cachePhotos } from './photos';
import { storeWorkingCopy } from './workingCopy';

/** An opened or newly created document together with where it is saved. */
export interface Session {
  document: PlanDocument;
  /** Undefined until the document is saved for the first time. */
  target?: FileTarget;
  fileName: string;
  savedToFile: boolean;
  /** Draft restored from the working copy, if any. */
  draft?: MealPlan;
}

export type SaveProblem =
  | { kind: 'conflict'; onDisk: PlanDocument }
  | { kind: 'cancelled' }
  | { kind: 'error'; message: string };

const samePlan = (a: MealPlan, b: MealPlan) => JSON.stringify(a) === JSON.stringify(b);

/** The file's content with the photos its versions refer to, taken from this device. */
const fileContent = async (doc: PlanDocument): Promise<string> => {
  const ids = referencedPhotoIds(doc);
  const known = Object.fromEntries(Object.entries(doc.photos ?? {}).filter(([id]) => ids.includes(id)));
  return serializeDocument(doc, { ...known, ...(await cachedPhotos(ids)) });
};

/**
 * Edits one document: the draft is validated live; saving appends a version
 * and writes the file, refusing to overwrite a file that was changed
 * elsewhere in the meantime.
 */
export const useDocumentEditor = (session: Session) => {
  const [document, setDocument] = useState(session.document);
  const [draft, setDraft] = useState(session.draft ?? latestRevision(session.document).plan);
  const [target, setTarget] = useState(session.target);
  const [fileName, setFileName] = useState(session.fileName);
  const [savedToFile, setSavedToFile] = useState(session.savedToFile);
  const [problem, setProblem] = useState<SaveProblem>();
  const [busy, setBusy] = useState(false);
  /** The state last read from or written to the file, for conflict detection. */
  const baseline = useRef<PlanDocument | undefined>(session.target ? session.document : undefined);

  const latest = latestRevision(document);
  const validation = useMemo(() => validateMealPlan(draft), [draft]);
  const isDirty = !samePlan(draft, latest.plan);
  const hasUnsavedWork = isDirty || !savedToFile;

  useEffect(() => {
    storeWorkingCopy({ document, draft, fileName, savedToFile });
  }, [document, draft, fileName, savedToFile]);

  useEffect(() => {
    if (!hasUnsavedWork) return;
    const warn = (event: BeforeUnloadEvent) => event.preventDefault();
    window.addEventListener('beforeunload', warn);
    return () => window.removeEventListener('beforeunload', warn);
  }, [hasUnsavedWork]);

  const write = async (next: PlanDocument, fileTarget: FileTarget, checkConflicts: boolean) => {
    if (checkConflicts && fileTarget.read && baseline.current) {
      const onDisk = parseDocument(await fileTarget.read());
      if (isChangedElsewhere(baseline.current, onDisk)) {
        setProblem({ kind: 'conflict', onDisk });
        return;
      }
    }
    await fileTarget.write(await fileContent(next));
    baseline.current = next;
    setTarget(fileTarget.overwritesInPlace ? fileTarget : undefined);
    setFileName(fileTarget.fileName);
    setSavedToFile(true);
  };

  /** Keeps `next` as the current document and writes it to its file. */
  const persist = async (next: PlanDocument, checkConflicts = true) => {
    setDocument(next);
    setSavedToFile(false);
    setProblem(undefined);
    setBusy(true);
    try {
      const fileTarget = target ?? (await chooseSaveTarget(fileNameFor(next)));
      if (fileTarget === undefined) {
        setProblem({ kind: 'cancelled' });
        return;
      }
      await write(next, fileTarget, checkConflicts);
    } catch (error) {
      setProblem(isAbortError(error) ? { kind: 'cancelled' } : { kind: 'error', message: String(error) });
    } finally {
      setBusy(false);
    }
  };

  return {
    document,
    draft,
    latest,
    fileName,
    savedToFile,
    overwritesInPlace: target?.overwritesInPlace ?? false,
    validation,
    isDirty,
    hasUnsavedWork,
    problem,
    busy,
    edit: (change: (plan: MealPlan) => MealPlan) => setDraft((plan) => change(plan)),
    discard: () => setDraft(latest.plan),
    save: (note: string) => {
      if (validation.ok) void persist(appendRevision(document, validation.plan, note, new Date()));
    },
    restore: (version: number) => {
      const next = restoreRevision(document, version, new Date());
      setDraft(latestRevision(next).plan);
      void persist(next);
    },
    /** Writes the current document again, e.g. after a cancelled save or for the first save of a new plan. */
    saveAgain: () => void persist(document),
    /** Conflict: take the file from disk and drop the local versions. */
    reloadFromDisk: (onDisk: PlanDocument) => {
      void cachePhotos(onDisk.photos);
      baseline.current = onDisk;
      setDocument(onDisk);
      setDraft(latestRevision(onDisk).plan);
      setSavedToFile(true);
      setProblem(undefined);
    },
    /** Conflict: overwrite the file on disk with the local document. */
    overwriteDisk: () => void persist(document, false),
    downloadCopy: () => void fileContent(document).then((content) => deliverFile(fileNameFor(document), content)).catch(() => undefined),
  };
};

export type DocumentEditor = ReturnType<typeof useDocumentEditor>;
