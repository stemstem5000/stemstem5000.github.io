import { useEffect, useMemo, useRef, useState } from 'react';
import { evaluateBudget, validateBudget, type Budget, type BudgetEvaluation } from '../domain';
import {
  appendRevision,
  fileNameFor,
  isChangedElsewhere,
  latestRevision,
  parseDocument,
  restoreRevision,
  serializeDocument,
  type BudgetDocument,
} from '../storage/budgetDocument';
import { chooseSaveTarget, deliverFile, isAbortError, type FileTarget } from './fileAccess';
import { storeWorkingCopy } from './workingCopy';

/** An opened or newly created document together with where it is saved. */
export interface Session {
  document: BudgetDocument;
  /** Undefined until the document is saved for the first time. */
  target?: FileTarget;
  fileName: string;
  savedToFile: boolean;
  /** Draft restored from the working copy, if any. */
  draft?: Budget;
}

export type SaveProblem =
  | { kind: 'conflict'; onDisk: BudgetDocument }
  | { kind: 'cancelled' }
  | { kind: 'error'; message: string };

const sameBudget = (a: Budget, b: Budget) => JSON.stringify(a) === JSON.stringify(b);

/**
 * Edits one document: the draft is validated and evaluated live; saving
 * appends a version and writes the file, refusing to overwrite a file that
 * was changed elsewhere in the meantime.
 */
export const useDocumentEditor = (session: Session) => {
  const [document, setDocument] = useState(session.document);
  const [draft, setDraft] = useState(session.draft ?? latestRevision(session.document).budget);
  const [target, setTarget] = useState(session.target);
  const [fileName, setFileName] = useState(session.fileName);
  const [savedToFile, setSavedToFile] = useState(session.savedToFile);
  const [problem, setProblem] = useState<SaveProblem>();
  const [busy, setBusy] = useState(false);
  /** The state last read from or written to the file, for conflict detection. */
  const baseline = useRef<BudgetDocument | undefined>(session.target ? session.document : undefined);

  const latest = latestRevision(document);
  const validation = useMemo(() => validateBudget(draft), [draft]);
  const isDirty = !sameBudget(draft, latest.budget);
  const hasUnsavedWork = isDirty || !savedToFile;

  // While the draft is invalid, keep showing the figures of the last valid state.
  // A stored document always holds a valid budget, so it is the starting point.
  const lastValid = useRef<{ budget: Budget; evaluation: BudgetEvaluation }>(undefined);
  const evaluated = useMemo(() => {
    if (validation.ok) lastValid.current = { budget: validation.budget, evaluation: evaluateBudget(validation.budget) };
    lastValid.current ??= { budget: latest.budget, evaluation: evaluateBudget(latest.budget) };
    return lastValid.current;
  }, [validation, latest]);

  useEffect(() => {
    storeWorkingCopy({ document, draft, fileName, savedToFile });
  }, [document, draft, fileName, savedToFile]);

  useEffect(() => {
    if (!hasUnsavedWork) return;
    const warn = (event: BeforeUnloadEvent) => event.preventDefault();
    window.addEventListener('beforeunload', warn);
    return () => window.removeEventListener('beforeunload', warn);
  }, [hasUnsavedWork]);

  const write = async (next: BudgetDocument, fileTarget: FileTarget, checkConflicts: boolean) => {
    if (checkConflicts && fileTarget.read && baseline.current) {
      const onDisk = parseDocument(await fileTarget.read());
      if (isChangedElsewhere(baseline.current, onDisk)) {
        setProblem({ kind: 'conflict', onDisk });
        return;
      }
    }
    await fileTarget.write(serializeDocument(next));
    baseline.current = next;
    setTarget(fileTarget.overwritesInPlace ? fileTarget : undefined);
    setFileName(fileTarget.fileName);
    setSavedToFile(true);
  };

  /** Keeps `next` as the current document and writes it to its file. */
  const persist = async (next: BudgetDocument, checkConflicts = true) => {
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
    evaluated,
    isDirty,
    hasUnsavedWork,
    problem,
    busy,
    edit: (change: (budget: Budget) => Budget) => setDraft((budget) => change(budget)),
    discard: () => setDraft(latest.budget),
    save: (note: string) => {
      if (validation.ok) void persist(appendRevision(document, validation.budget, note, new Date()));
    },
    restore: (version: number) => {
      const next = restoreRevision(document, version, new Date());
      setDraft(latestRevision(next).budget);
      void persist(next);
    },
    /** Writes the current document again, e.g. after a cancelled save or for the first save of a new budget. */
    saveAgain: () => void persist(document),
    /** Conflict: take the file from disk and drop the local versions. */
    reloadFromDisk: (onDisk: BudgetDocument) => {
      baseline.current = onDisk;
      setDocument(onDisk);
      setDraft(latestRevision(onDisk).budget);
      setSavedToFile(true);
      setProblem(undefined);
    },
    /** Conflict: overwrite the file on disk with the local document. */
    overwriteDisk: () => void persist(document, false),
    downloadCopy: () => void deliverFile(fileNameFor(document), serializeDocument(document)).catch(() => undefined),
  };
};

export type DocumentEditor = ReturnType<typeof useDocumentEditor>;
