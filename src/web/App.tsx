import { useEffect, useState, type FormEvent } from 'react';
import { AdminView } from './components/AdminView';
import { HouseholdGate } from './components/HouseholdGate';
import { clearAccess, clearKey, loadAccess, parseInvite, storeAccess, type DeviceAccess } from './device';

/** An invite link opened in the browser: remember it and remove the secret from the address bar. */
const acceptInviteFromUrl = (): void => {
  const access = parseInvite(location.hash);
  if (access) {
    storeAccess(access);
    history.replaceState(null, '', location.pathname + location.search);
  }
};

const isAdminRoute = () => location.hash === '#admin';

const Welcome = ({ onJoin }: { onJoin: (access: DeviceAccess) => void }) => {
  const [text, setText] = useState('');
  const [error, setError] = useState<string>();

  const submit = (event: FormEvent) => {
    event.preventDefault();
    const access = parseInvite(text);
    if (access) onJoin(access);
    else setError('Das ist kein gültiger Einladungslink.');
  };

  return (
    <main className="app app--narrow">
      <header className="header"><h1>Mahlzeitenplan</h1></header>
      <form className="card start-card" onSubmit={submit}>
        <h2>Einladung einfügen</h2>
        <p className="muted">
          Der Mahlzeitenplan ist nur mit Einladung nutzbar. Öffne den Einladungslink, den du bekommen hast, oder füge
          ihn hier ein – z. B. in der App auf dem Home-Bildschirm.
        </p>
        <label className="field">
          <span className="field__label">Einladungslink</span>
          <textarea rows={3} value={text} onChange={(e) => { setText(e.target.value); setError(undefined); }} spellCheck={false} />
        </label>
        <button type="submit" className="button button--primary" disabled={text.trim() === ''}>Weiter</button>
        {error && <p className="banner banner--error" role="alert">{error}</p>}
      </form>
      <p className="muted privacy-note">
        Eure Pläne werden im Browser verschlüsselt, bevor sie gespeichert werden. Ohne eure Passphrase kann sie niemand lesen.
      </p>
    </main>
  );
};

export const App = () => {
  const [access, setAccess] = useState<DeviceAccess | undefined>(() => {
    acceptInviteFromUrl();
    return loadAccess();
  });
  const [admin, setAdmin] = useState(isAdminRoute);

  useEffect(() => {
    const onHash = () => {
      acceptInviteFromUrl();
      setAccess(loadAccess());
      setAdmin(isAdminRoute());
    };
    window.addEventListener('hashchange', onHash);
    return () => window.removeEventListener('hashchange', onHash);
  }, []);

  if (admin) return <AdminView onBack={() => { history.replaceState(null, '', location.pathname); setAdmin(false); }} />;

  if (!access) {
    return <Welcome onJoin={(next) => { storeAccess(next); setAccess(next); }} />;
  }

  const leave = () => {
    void clearKey(access.householdId);
    clearAccess();
    setAccess(undefined);
  };

  return <HouseholdGate key={`${access.householdId}|${access.token}`} access={access} onLeave={leave} />;
};
