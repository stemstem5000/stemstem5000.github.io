import { useEffect, useState, type FormEvent } from 'react';
import { formatDateTime } from '../format';
import { ApiRequestError, clientsApi, type ClientInfo } from '../planClient';

const describeError = (error: unknown): string => {
  if (!(error instanceof ApiRequestError)) return String(error);
  const { error: e } = error;
  if (e.kind === 'validation') return `Ungültiger Plan: ${e.issues.map((i) => `${i.path} ${i.message}`).join(', ')}`;
  if (e.kind === 'other') return e.message;
  return 'Konflikt – bitte neu laden.';
};

const CreateClientForm = ({ onCreate }: { onCreate: (name: string) => Promise<void> }) => {
  const [name, setName] = useState('');

  const submit = async (event: FormEvent) => {
    event.preventDefault();
    await onCreate(name);
  };

  return (
    <form className="card create-client" onSubmit={(e) => void submit(e).catch(() => undefined)}>
      <h2>Neuer Mandant</h2>
      <label className="field">
        <span className="field__label">Name</span>
        <input value={name} onChange={(e) => setName(e.target.value)} placeholder="z. B. Anna" maxLength={100} />
      </label>
      <p className="muted">Der Mandant startet mit einem leeren Plan; Anlagen und Beträge erfasst du danach unter «Eingaben».</p>
      <button type="submit" className="button button--primary" disabled={name.trim() === ''}>Anlegen</button>
    </form>
  );
};

interface ClientRowProps {
  client: ClientInfo;
  onOpen: () => void;
  onRename: (name: string) => Promise<void>;
  onDelete: () => Promise<void>;
}

const ClientRow = ({ client, onOpen, onRename, onDelete }: ClientRowProps) => {
  const [editing, setEditing] = useState(false);
  const [name, setName] = useState(client.name);

  const saveName = async (event: FormEvent) => {
    event.preventDefault();
    await onRename(name);
    setEditing(false);
  };

  const confirmDelete = () => {
    const message = `Mandant «${client.name}» mit allen ${client.version} Versionen endgültig löschen? Das kann nicht rückgängig gemacht werden.`;
    if (window.confirm(message)) void onDelete();
  };

  return (
    <li className="client">
      {editing ? (
        <form className="client__rename" onSubmit={(e) => void saveName(e).catch(() => undefined)}>
          <input value={name} onChange={(e) => setName(e.target.value)} maxLength={100} autoFocus aria-label="Neuer Name" />
          <button type="submit" className="button" disabled={name.trim() === ''}>OK</button>
          <button type="button" className="button button--ghost" onClick={() => { setName(client.name); setEditing(false); }}>Abbrechen</button>
        </form>
      ) : (
        <button type="button" className="client__open" onClick={onOpen}>
          <span className="client__name">{client.name}</span>
          <span className="muted">Version {client.version} · zuletzt geändert {formatDateTime(client.updatedAt)}</span>
        </button>
      )}
      {!editing && (
        <span className="client__actions">
          <button type="button" className="button button--ghost" onClick={() => setEditing(true)}>Umbenennen</button>
          <button type="button" className="button button--ghost button--danger" onClick={confirmDelete}>Löschen</button>
        </span>
      )}
    </li>
  );
};

/** Start screen: choose a client (Mandant) or create a new one. */
export const ClientPicker = ({ onSelect }: { onSelect: (id: string) => void }) => {
  const [clients, setClients] = useState<ClientInfo[]>();
  const [error, setError] = useState<string>();

  const refresh = () => clientsApi.list().then(setClients);

  useEffect(() => {
    refresh().catch((e) => setError(describeError(e)));
  }, []);

  /** Runs an action and shows its error; rethrows so forms keep their input. */
  const guarded = async (action: () => Promise<void>) => {
    setError(undefined);
    try {
      await action();
    } catch (e) {
      setError(describeError(e));
      throw e;
    }
  };

  if (!clients) {
    return <main className="app"><p className="muted">{error ?? 'Lade …'}</p></main>;
  }

  return (
    <main className="app">
      <header className="header"><h1>Finanzplan</h1></header>
      {error && <p className="banner banner--error" role="alert">{error}</p>}
      <div className="grid-2">
        <section className="card">
          <h2>Mandant wählen</h2>
          {clients.length === 0 ? (
            <p className="muted">Noch keine Mandanten – lege rechts den ersten an.</p>
          ) : (
            <ul className="clients">
              {clients.map((client) => (
                <ClientRow
                  key={client.id}
                  client={client}
                  onOpen={() => onSelect(client.id)}
                  onRename={(name) => guarded(async () => { await clientsApi.rename(client.id, name); await refresh(); })}
                  onDelete={() => guarded(async () => { await clientsApi.remove(client.id); await refresh(); })}
                />
              ))}
            </ul>
          )}
        </section>
        <CreateClientForm onCreate={(name) => guarded(async () => onSelect((await clientsApi.create(name)).id))} />
      </div>
    </main>
  );
};
