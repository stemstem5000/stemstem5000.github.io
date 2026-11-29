import { useState } from 'react';
import type { FinancialPlan } from '../domain';
import { createDocument, fileNameFor } from '../storage/planDocument';
import { DocumentWorkspace } from './components/DocumentWorkspace';
import { NewClientWizard } from './components/NewClientWizard';
import { StartScreen } from './components/StartScreen';
import type { Session } from './useDocumentEditor';
import { loadWorkingCopy } from './workingCopy';

type View =
  | { kind: 'start' }
  | { kind: 'wizard'; name: string }
  | { kind: 'workspace'; session: Session };

/** A new, not yet saved document for a plan created by the user. */
const newSession = (name: string, plan: FinancialPlan, note: string): Session => {
  const document = createDocument(name, plan, note, new Date());
  return { document, fileName: fileNameFor(document), savedToFile: false };
};

export const App = () => {
  const [view, setView] = useState<View>({ kind: 'start' });
  const toStart = () => setView({ kind: 'start' });
  const open = (session: Session) => setView({ kind: 'workspace', session });

  switch (view.kind) {
    case 'start':
      return (
        <StartScreen
          workingCopy={loadWorkingCopy()}
          onStart={open}
          onCreateEmpty={(name, plan) => open(newSession(name, plan, 'Neuer Mandant'))}
          onStartWizard={(name) => setView({ kind: 'wizard', name })}
        />
      );
    case 'wizard':
      return (
        <NewClientWizard
          initialName={view.name}
          onCancel={toStart}
          onFinish={(name, plan) => open(newSession(name, plan, 'Erstellt mit Assistent'))}
        />
      );
    case 'workspace':
      return <DocumentWorkspace session={view.session} onClose={toStart} />;
  }
};
