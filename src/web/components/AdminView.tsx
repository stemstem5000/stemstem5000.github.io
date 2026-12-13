import { useState, type FormEvent } from 'react';
import { ConflictError, type DataStore } from '../../storage/github';
import {
  generateAdminKeys,
  importPrivateKey,
  keysMatch,
  loadRegistry,
  newHouseholdId,
  REGISTRY_PATH,
  serializeRegistry,
  signRegistry,
  type AdminKeys,
  type RegistryEntry,
} from '../../storage/registry';
import { ADMIN_PUBLIC_KEY, DATA_REPO, openDataStore } from '../config';
import { inviteLink } from '../device';
import { describeError } from '../errors';
import { MAX_REQUEST_NAME, type HouseholdRequest } from '../householdRequest';
import { formatDateTime } from '../format';

/**
 * The admin area (#admin): create the signing key once, then add or remove
 * households and hand out invitations. Nothing entered here is stored.
 */

interface Connection {
  store: DataStore;
  privateKey: CryptoKey;
  households: RegistryEntry[];
  /** sha of registry.json, null while it does not exist yet. */
  sha: string | null;
  /** The newest registry was forged; the last valid one is shown and the next save repairs it. */
  tampered: boolean;
}

const appUrl = () => `${location.origin}${location.pathname}`;

const CopyField = ({ label, value }: { label: string; value: string }) => {
  const [copied, setCopied] = useState(false);
  return (
    <label className="field">
      <span className="field__label">{label}</span>
      <textarea readOnly rows={3} value={value} onFocus={(e) => e.target.select()} />
      <button type="button" className="button copy-button" onClick={() => void navigator.clipboard.writeText(value).then(() => setCopied(true))}>
        {copied ? 'Kopiert ✓' : 'Kopieren'}
      </button>
    </label>
  );
};

const KeySetup = () => {
  const [keys, setKeys] = useState<AdminKeys>();
  return (
    <section className="card stack">
      <h2>Admin-Schlüssel erzeugen</h2>
      <p className="muted">
        Einmalig: Der Schlüssel signiert das Haushaltsverzeichnis. Nur damit lassen sich Haushalte hinzufügen.
      </p>
      {!keys ? (
        <button type="button" className="button button--primary" onClick={() => void generateAdminKeys().then(setKeys)}>
          Schlüssel erzeugen
        </button>
      ) : (
        <>
          <p className="banner">
            <strong>1.</strong> Den privaten Schlüssel jetzt im Passwortmanager speichern – er wird nirgends abgelegt und lässt sich
            nicht wiederherstellen. <strong>2.</strong> Den öffentlichen Schlüssel in <code>src/web/config.ts</code> als
            <code> ADMIN_PUBLIC_KEY</code> eintragen und veröffentlichen.
          </p>
          <CopyField label="Privater Schlüssel (geheim!)" value={JSON.stringify(keys.privateJwk)} />
          <CopyField label="Öffentlicher Schlüssel (für config.ts)" value={JSON.stringify(keys.publicJwk)} />
        </>
      )}
    </section>
  );
};

const ConnectForm = ({ onConnected }: { onConnected: (connection: Connection) => void }) => {
  const [privateKeyText, setPrivateKeyText] = useState('');
  const [token, setToken] = useState('');
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string>();

  const submit = async (event: FormEvent) => {
    event.preventDefault();
    setBusy(true);
    setError(undefined);
    try {
      const privateKey = await importPrivateKey(privateKeyText);
      if (!(await keysMatch(privateKey, ADMIN_PUBLIC_KEY!))) throw new Error('Der Admin-Schlüssel passt nicht zu dieser App.');
      const store = openDataStore(token.trim());
      const registry = await loadRegistry(store, ADMIN_PUBLIC_KEY!);
      onConnected({ store, privateKey, households: registry?.households ?? [], sha: registry?.sha ?? null, tampered: registry?.tampered ?? false });
    } catch (e) {
      setError(e instanceof Error && e.name === 'Error' ? e.message : describeError(e));
    } finally {
      setBusy(false);
    }
  };

  return (
    <form className="card stack" onSubmit={(e) => void submit(e)}>
      <h2>Anmelden als Admin</h2>
      <p className="muted">Beides wird nur für diese Sitzung verwendet und nicht gespeichert.</p>
      <label className="field">
        <span className="field__label">Privater Admin-Schlüssel</span>
        <textarea rows={3} value={privateKeyText} onChange={(e) => setPrivateKeyText(e.target.value)} spellCheck={false} />
      </label>
      <label className="field">
        <span className="field__label">GitHub-Token mit Schreibrecht auf {DATA_REPO.owner}/{DATA_REPO.repo}</span>
        <input type="password" value={token} onChange={(e) => setToken(e.target.value)} autoComplete="off" />
      </label>
      <button type="submit" className="button button--primary" disabled={busy || privateKeyText === '' || token === ''}>
        {busy ? 'Verbinde …' : 'Verbinden'}
      </button>
      {error && <p className="banner banner--error" role="alert">{error}</p>}
    </form>
  );
};

const InviteForm = ({ householdId }: { householdId: string }) => {
  const [token, setToken] = useState('');
  return (
    <div className="invite">
      <label className="field">
        <span className="field__label">Token dieses Haushalts</span>
        <input type="password" value={token} onChange={(e) => setToken(e.target.value)} autoComplete="off" placeholder="github_pat_…" />
      </label>
      <p className="muted">
        Noch keinen? <a href="https://github.com/settings/personal-access-tokens/new" target="_blank" rel="noopener noreferrer">Token auf GitHub erstellen</a>
        {' '}(Fine-grained, nur Repository {DATA_REPO.repo}, «Contents: Read and write»).
      </p>
      {token.trim() !== '' && (
        <>
          <CopyField label="Einladungslink" value={inviteLink({ householdId, token: token.trim() }, appUrl())} />
          {typeof navigator.share === 'function' && (
            <button type="button" className="button"
              onClick={() => void navigator.share({ title: 'Einladung zum Mahlzeitenplan', url: inviteLink({ householdId, token: token.trim() }, appUrl()) }).catch(() => undefined)}>
              Einladungslink teilen …
            </button>
          )}
          <p className="muted">Der Link enthält den Token: nur direkt an den Haushalt schicken (z. B. Signal), nicht in Gruppen oder öffentlich.</p>
        </>
      )}
    </div>
  );
};

/** A request a household sent as link: check the name and approve it with one click. */
const RequestPanel = ({ request, households, busy, onApprove, onDismiss }: {
  request: HouseholdRequest;
  households: RegistryEntry[];
  busy: boolean;
  onApprove: (label: string) => void;
  onDismiss: () => void;
}) => {
  const [label, setLabel] = useState(request.name);
  const duplicate = households.some((h) => h.label.trim().toLocaleLowerCase('de') === label.trim().toLocaleLowerCase('de'));
  return (
    <form className="request-panel stack" onSubmit={(e) => { e.preventDefault(); onApprove(label.trim()); }}>
      <div>
        <h3>Anfrage von «{request.name}»</h3>
        {request.message
          ? <p className="request-panel__message">{request.message}</p>
          : <p className="muted">Ohne Nachricht.</p>}
        <p className="muted">Prüfe, ob du die Anfrage wirklich von diesem Haushalt bekommen hast. Der Link selbst beweist nichts.</p>
      </div>
      <label className="field">
        <span className="field__label">Name im Verzeichnis</span>
        <input value={label} maxLength={MAX_REQUEST_NAME} onChange={(e) => setLabel(e.target.value)} />
      </label>
      {duplicate && <p className="banner">Es gibt schon einen Haushalt mit diesem Namen. Ist die Anfrage doppelt?</p>}
      <div className="button-row">
        <button type="submit" className="button button--primary" disabled={busy || label.trim() === ''}>Freischalten</button>
        <button type="button" className="button button--ghost" onClick={onDismiss}>Verwerfen</button>
      </div>
    </form>
  );
};

interface HouseholdsProps {
  connection: Connection;
  onChange: (connection: Connection) => void;
  request?: HouseholdRequest;
  onRequestDone: () => void;
}

const Households = ({ connection, onChange, request, onRequestDone }: HouseholdsProps) => {
  const [label, setLabel] = useState('');
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string>();
  const [inviteFor, setInviteFor] = useState<string>();

  /** Signs and writes the new list. On a conflict the latest list is loaded and nothing is written. */
  const publish = async (households: RegistryEntry[]) => {
    setBusy(true);
    setError(undefined);
    try {
      const registry = await signRegistry(connection.privateKey, households);
      const sha = await connection.store.write(REGISTRY_PATH, serializeRegistry(registry), connection.sha, 'Haushaltsverzeichnis aktualisiert');
      onChange({ ...connection, households, sha, tampered: false });
      return true;
    } catch (e) {
      if (e instanceof ConflictError) {
        const latest = await loadRegistry(connection.store, ADMIN_PUBLIC_KEY!);
        onChange({ ...connection, households: latest?.households ?? [], sha: latest?.sha ?? null, tampered: latest?.tampered ?? false });
        setError('Das Verzeichnis wurde inzwischen geändert und neu geladen. Bitte nochmals versuchen.');
      } else {
        setError(describeError(e));
      }
      return false;
    } finally {
      setBusy(false);
    }
  };

  /** Adds a household; true if it worked. Its invitation is opened right away. */
  const addHousehold = async (name: string) => {
    const entry: RegistryEntry = { id: newHouseholdId(), label: name, createdAt: new Date().toISOString() };
    if (!(await publish([...connection.households, entry]))) return false;
    setInviteFor(entry.id);
    return true;
  };

  const add = async (event: FormEvent) => {
    event.preventDefault();
    if (await addHousehold(label.trim())) setLabel('');
  };

  const approve = async (name: string) => {
    if (await addHousehold(name)) onRequestDone();
  };

  const remove = (entry: RegistryEntry) => {
    const message = `«${entry.label}» aus dem Verzeichnis entfernen? Der Haushalt kann die App danach nicht mehr öffnen. `
      + 'Seine verschlüsselte Datei bleibt im Repository; den Token des Haushalts auf GitHub löschen.';
    if (window.confirm(message)) void publish(connection.households.filter((h) => h.id !== entry.id));
  };

  return (
    <section className="card stack">
      <div>
        <h2>Haushalte</h2>
        <p className="muted">
          Für jeden Haushalt auf GitHub einen eigenen Token erstellen (Fine-grained, nur Repository {DATA_REPO.repo},
          Berechtigung «Contents: Read and write»). Mit dem Einladungslink richtet der Haushalt seine Passphrase ein.
        </p>
      </div>
      {connection.tampered && (
        <div className="banner banner--error" role="alert">
          <p>
            Das Haushaltsverzeichnis wurde ohne deinen Schlüssel verändert – jemand mit einem Token hat es überschrieben.
            Die Apps verwenden weiterhin die letzte gültige Version (unten). Alle Tokens laufen über deinen Account, darum
            zeigt GitHub bei den Commits nicht, welcher Haushalt es war. Anhaltspunkt: «Last used» in der Token-Übersicht.
            Im Zweifel alle Tokens ersetzen und neue Einladungslinks verschicken.
          </p>
          <button type="button" className="button" disabled={busy} onClick={() => void publish(connection.households)}>Gültige Version wiederherstellen</button>
        </div>
      )}
      {request && (
        <RequestPanel key={request.name} request={request} households={connection.households} busy={busy}
          onApprove={(name) => void approve(name)} onDismiss={onRequestDone} />
      )}
      {connection.households.length === 0 && <p className="empty">Noch keine Haushalte.</p>}
      <ul className="households">
        {connection.households.map((entry) => (
          <li key={entry.id} className="household">
            <div className="household__head">
              <span className="household__name">{entry.label}</span>
              <span className="muted">{entry.id} · seit {formatDateTime(entry.createdAt)}</span>
              <span className="row-actions">
                <button type="button" className="button button--ghost" onClick={() => setInviteFor(inviteFor === entry.id ? undefined : entry.id)}>
                  Einladungslink
                </button>
                <button type="button" className="button button--ghost button--danger" disabled={busy} onClick={() => remove(entry)}>Entfernen</button>
              </span>
            </div>
            {inviteFor === entry.id && <InviteForm householdId={entry.id} />}
          </li>
        ))}
      </ul>
      <form className="add-meal" onSubmit={(e) => void add(e)}>
        <input value={label} onChange={(e) => setLabel(e.target.value)} placeholder="Neuer Haushalt, z. B. WG Bern" maxLength={100} aria-label="Bezeichnung" />
        <button type="submit" className="button button--primary" disabled={busy || label.trim() === ''}>Hinzufügen</button>
      </form>
      <p className="muted">Die Bezeichnung sehen alle mit Zugriff auf das Repository; die Pläne selbst bleiben verschlüsselt.</p>
      {error && <p className="banner banner--error" role="alert">{error}</p>}
    </section>
  );
};

interface AdminViewProps {
  /** A household's request, opened from its link. */
  request?: HouseholdRequest;
  /** The request was approved or dismissed. */
  onRequestDone: () => void;
  onBack: () => void;
}

export const AdminView = ({ request, onRequestDone, onBack }: AdminViewProps) => {
  const [connection, setConnection] = useState<Connection>();
  return (
    <main className="app app--narrow">
      <header className="header">
        <div className="header__title">
          <button type="button" className="button button--ghost" onClick={onBack}>← Zurück</button>
          <h1>Admin</h1>
        </div>
      </header>
      {ADMIN_PUBLIC_KEY === null ? <KeySetup /> : connection ? (
        <Households connection={connection} onChange={setConnection} request={request} onRequestDone={onRequestDone} />
      ) : (
        <>
          {request && (
            <section className="card">
              <h2>Anfrage von «{request.name}»</h2>
              <p className="muted">Melde dich unten als Admin an, um sie zu prüfen und freizuschalten.</p>
            </section>
          )}
          <ConnectForm onConnected={setConnection} />
        </>
      )}
    </main>
  );
};
