import { useState } from 'react';
import type { Budget } from '../domain';
import { createDocument, fileNameFor } from '../storage/budgetDocument';
import { BudgetWizard } from './components/BudgetWizard';
import { DocumentWorkspace } from './components/DocumentWorkspace';
import { StartScreen } from './components/StartScreen';
import type { Session } from './useDocumentEditor';
import { loadWorkingCopy } from './workingCopy';

type View =
  | { kind: 'start' }
  | { kind: 'wizard'; name: string }
  | { kind: 'workspace'; session: Session };

/** A new, not yet saved document for a budget created by the user. */
const newSession = (name: string, budget: Budget, note: string): Session => {
  const document = createDocument(name, budget, note, new Date());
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
          onCreateEmpty={(name, budget) => open(newSession(name, budget, 'Neues Budget'))}
          onStartWizard={(name) => setView({ kind: 'wizard', name })}
        />
      );
    case 'wizard':
      return (
        <BudgetWizard
          initialName={view.name}
          onCancel={toStart}
          onFinish={(name, budget) => open(newSession(name, budget, 'Erstellt mit Assistent'))}
        />
      );
    case 'workspace':
      return <DocumentWorkspace session={view.session} onClose={toStart} />;
  }
};
