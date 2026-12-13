import { createContext, useContext } from 'react';

/**
 * Signals that a step of editing is finished, e.g. a dialog was closed: the
 * shared mode then saves soon instead of waiting for the edits to rest.
 * The local mode saves by hand and ignores it.
 */
export const StepDoneContext = createContext<() => void>(() => undefined);

export const useStepDone = (): (() => void) => useContext(StepDoneContext);
