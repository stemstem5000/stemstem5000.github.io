import { useEffect, useState } from 'react';
import type { MealPlan } from '../domain';
import { createDocument, fileNameFor } from '../storage/planDocument';
import { AdminView } from './components/AdminView';
import { HouseholdGate } from './components/HouseholdGate';
import { LocalWorkspace } from './components/LocalWorkspace';
import { StartScreen } from './components/StartScreen';
import { clearAccess, clearKey, loadAccess, parseInvite, storeAccess, type DeviceAccess } from './device';
import { parseRequest, type HouseholdRequest } from './householdRequest';
import type { Session } from './useDocumentEditor';
import { loadWorkingCopy } from './workingCopy';

/**
 * Two ways to keep a plan: locally in a file (like the budget app) or shared
 * through the encrypted GitHub data repository. A device logged in to a
 * shared household opens it directly; the start page offers both modes.
 */

type View =
  | { kind: 'start' }
  | { kind: 'local'; session: Session }
  | { kind: 'shared' }
  | { kind: 'admin'; request?: HouseholdRequest };

const LAST_MODE_KEY = 'meal-plan-app:last-mode';

/** An invite link opened in the browser: remember it and remove the secret from the address bar. True if there was one. */
const acceptInviteFromUrl = (): boolean => {
  const access = parseInvite(location.hash);
  if (!access) return false;
  storeAccess(access);
  history.replaceState(null, '', location.pathname + location.search);
  return true;
};

const isAdminRoute = () => location.hash === '#admin';

/** The admin area, for #admin or a household's request link. */
const adminView = (): View | undefined => {
  if (isAdminRoute()) return { kind: 'admin' };
  const request = parseRequest(location.hash);
  return request ? { kind: 'admin', request } : undefined;
};

/** Where the app opens: the admin area, a fresh invitation, the shared plan last used, or the start page. */
const initialView = (): View => {
  const admin = adminView();
  if (admin) return admin;
  if (acceptInviteFromUrl()) return { kind: 'shared' };
  return loadAccess() && localStorage.getItem(LAST_MODE_KEY) !== 'local' ? { kind: 'shared' } : { kind: 'start' };
};

/** A new, not yet saved local document. */
const newSession = (name: string, plan: MealPlan): Session => {
  const document = createDocument(name, plan, 'Neuer Plan', new Date());
  return { document, fileName: fileNameFor(document), savedToFile: false };
};

export const App = () => {
  const [view, setView] = useState<View>(initialView);
  const [access, setAccess] = useState<DeviceAccess | undefined>(loadAccess);

  useEffect(() => {
    const onHash = () => {
      const admin = adminView();
      if (admin) {
        setView(admin);
      } else if (acceptInviteFromUrl()) {
        setAccess(loadAccess());
        setView({ kind: 'shared' });
      }
    };
    window.addEventListener('hashchange', onHash);
    return () => window.removeEventListener('hashchange', onHash);
  }, []);

  // Remember the mode, so the app opens where it was left.
  useEffect(() => {
    if (view.kind === 'local' || view.kind === 'shared') localStorage.setItem(LAST_MODE_KEY, view.kind);
  }, [view.kind]);

  const toStart = () => setView({ kind: 'start' });

  const startScreen = (
    <StartScreen
      workingCopy={loadWorkingCopy()}
      sharedAccess={access}
      onStartLocal={(session) => setView({ kind: 'local', session })}
      onCreateLocal={(name, plan) => setView({ kind: 'local', session: newSession(name, plan) })}
      onOpenShared={() => setView({ kind: 'shared' })}
      onJoin={(next) => {
        storeAccess(next);
        setAccess(next);
        setView({ kind: 'shared' });
      }}
    />
  );

  switch (view.kind) {
    case 'admin':
      return (
        <AdminView request={view.request}
          onRequestDone={() => {
            history.replaceState(null, '', `${location.pathname}#admin`);
            setView({ kind: 'admin' });
          }}
          onBack={() => { history.replaceState(null, '', location.pathname); toStart(); }} />
      );

    case 'local':
      return <LocalWorkspace session={view.session} onClose={toStart} />;

    case 'shared': {
      if (!access) return startScreen;
      const leave = () => {
        void clearKey(access.householdId);
        clearAccess();
        setAccess(undefined);
        toStart();
      };
      return <HouseholdGate key={`${access.householdId}|${access.token}`} access={access} onLeave={leave} onHome={toStart} />;
    }

    case 'start':
      return startScreen;
  }
};
