import { useEffect, useState, type FormEvent } from 'react';
import { formatDateTime } from '../format';
import { ApiRequestError, clientsApi, type ClientInfo, type ClientSource, type PlanTemplate } from '../planClient';

const IMPORT_OPTION = '__import';

const describeError = (error: unknown): string => {
  if (!(error instanceof ApiRequestError)) return String(error);
  const { error: e } = error;
  if (e.kind === 'validation') return `Ungültiger Plan: ${e.issues.map((i) => `${i.path} ${i.message}`).join(', ')}`;
  if (e.kind === 'other') return e.message;
  return 'Konflikt – bitte neu laden.';
};

const readJsonFile = async (file: File): Promise<unknown> => {
  try {
    return JSON.parse(await file.text());
  } catch {
    throw new Error(`${file.name} ist keine gültige JSON-Datei.`);
  }
};

interface CreateClientFormProps {
  templates: PlanTemplate[];
  onCreate: (name: string, source: ClientSource) => Promise<void>;
}

const CreateClientForm = ({ templates, onCreate }: CreateClientFormProps) => {
  const [name, setName] = useState('');
  const [templateId, setTemplateId] = useState(templates[0]?.id ?? IMPORT_OPTION);
  const [file, setFile] = useState<File>();
  const isImport = templateId === IMPORT_OPTION;
  const canSubmit = name.trim() !== '' && (!isImport || file !== undefined);

  const submit = async (event: FormEvent) => {
    event.preventDefault();
    const source: ClientSource = isImport ? { plan: await readJsonFile(file!) } : { templateId };
    await onCreate(name, source);
  };

  return (
    <form className="card create-client" onSubmit={(e) => void submit(e).catch(() => undefined)}>
      <h2>Neuer Mandant</h2>
      <label className="field">
        <span className="field__label">Name</span>
        <input value={name} onChange={(e) => setName(e.target.value)} placeholder="z. B. Anna" maxLength={100} />
      </label>
      <label className="field">
        <span className="field__label">Start mit</span>
        <select value={templateId} onChange={(e) => setTemplateId(e.target.value)}>
          {templates.map((t) => (
            <option key={t.id} value={t.id}>{t.name}</option>
          ))}
          <option value={IMPORT_OPTION}>JSON-Datei importieren …</option>
        </select>
      </label>
      {isImport && (
        <label className="field">
          <span className="field__label">Datei (Export aus «Versionen»)</span>
          <input type="file" accept="application/json,.json" onChange={(e) => setFile(e.target.files?.[0])} />
        </label>
      )}
      <button type="submit" className="button button--primary" disabled={!canSubmit}>Anlegen</button>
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
  const [templates, setTemplates] = useState<PlanTemplate[]>();
  const [error, setError] = useState<string>();

  const refresh = () => clientsApi.list().then(setClients);

  useEffect(() => {
    Promise.all([refresh(), clientsApi.templates().then(setTemplates)]).catch((e) => setError(describeError(e)));
  }, []);

  /** Runs an action and shows its error; rethrows so forms keep their input. */
  const guarded = async (action: () => Promise<void>) => {
    setError(undefined);
    try {
      await action();
    } catch (e) {
      setError(e instanceof Error && !(e instanceof ApiRequestError) ? e.message : describeError(e));
      throw e;
    }
  };

  if (!clients || !templates) {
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
        <CreateClientForm
          templates={templates}
          onCreate={(name, source) => guarded(async () => onSelect((await clientsApi.create(name, source)).id))}
        />
      </div>
    </main>
  );
};
