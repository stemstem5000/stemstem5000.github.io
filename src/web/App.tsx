import { useState } from 'react';
import { DocumentWorkspace } from './components/DocumentWorkspace';
import { StartScreen } from './components/StartScreen';
import type { Session } from './useDocumentEditor';
import { loadWorkingCopy } from './workingCopy';

export const App = () => {
  const [session, setSession] = useState<Session>();

  if (session === undefined) {
    return <StartScreen workingCopy={loadWorkingCopy()} onStart={setSession} />;
  }

  return <DocumentWorkspace session={session} onClose={() => setSession(undefined)} />;
};
