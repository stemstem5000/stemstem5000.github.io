import { useState } from 'react';
import type { MealPlan } from '../domain';
import { createDocument, fileNameFor } from '../storage/planDocument';
import { DocumentWorkspace } from './components/DocumentWorkspace';
import { StartScreen } from './components/StartScreen';
import type { Session } from './useDocumentEditor';
import { loadWorkingCopy } from './workingCopy';

type View = { kind: 'start' } | { kind: 'workspace'; session: Session };

/** A new, not yet saved document for a plan created by the user. */
const newSession = (name: string, plan: MealPlan, note: string): Session => {
  const document = createDocument(name, plan, note, new Date());
  return { document, fileName: fileNameFor(document), savedToFile: false };
};

export const App = () => {
  const [view, setView] = useState<View>({ kind: 'start' });
  const open = (session: Session) => setView({ kind: 'workspace', session });

  switch (view.kind) {
    case 'start':
      return (
        <StartScreen
          workingCopy={loadWorkingCopy()}
          onStart={open}
          onCreate={(name, plan) => open(newSession(name, plan, 'Neuer Plan'))}
        />
      );
    case 'workspace':
      return <DocumentWorkspace session={view.session} onClose={() => setView({ kind: 'start' })} />;
  }
};
