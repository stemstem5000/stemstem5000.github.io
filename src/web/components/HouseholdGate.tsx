import { useCallback, useEffect, useState, type FormEvent } from 'react';
import { createEmptyPlan, createExamplePlan } from '../../domain';
import { DecryptionError, deriveKey, newKdfParams, type KdfParams } from '../../storage/crypto';
import { ConflictError, type DataStore } from '../../storage/github';
import { decryptHousehold, type HouseholdFile } from '../../storage/householdFile';
import { createHousehold, readHouseholdFile, type Household, type Synced } from '../../storage/householdSync';
import { loadRegistry, type RegistryEntry } from '../../storage/registry';
import { ADMIN_PUBLIC_KEY, openDataStore } from '../config';
import { loadKey, storeKey, type DeviceAccess } from '../device';
import { describeError } from '../errors';
import { Workspace } from './Workspace';

type Phase =
  | { kind: 'loading' }
  | { kind: 'error'; message: string; accessProblem: boolean }
  | { kind: 'setup'; entry: RegistryEntry }
  | { kind: 'unlock'; entry: RegistryEntry; file: HouseholdFile; sha: string }
  | { kind: 'ready'; entry: RegistryEntry; household: Household; synced: Synced };

interface GateProps {
  access: DeviceAccess;
  onLeave: () => void;
}

export const MIN_PASSPHRASE = 10;

/** Checks the household against the signed registry, then sets it up, unlocks it or opens it. */
const resolve = async (store: DataStore, access: DeviceAccess): Promise<Phase> => {
  if (ADMIN_PUBLIC_KEY === null) {
    return { kind: 'error', message: 'Die App ist noch nicht fertig eingerichtet: Der Admin-Schlüssel fehlt.', accessProblem: false };
  }
  const registry = await loadRegistry(store, ADMIN_PUBLIC_KEY);
  if (registry === null) return { kind: 'error', message: 'Es gibt noch kein Haushaltsverzeichnis.', accessProblem: false };
  const entry = registry.households.find((h) => h.id === access.householdId);
  if (entry === undefined) {
    return { kind: 'error', message: 'Dieser Haushalt ist nicht (mehr) freigegeben. Bitte um einen neuen Einladungslink.', accessProblem: true };
  }

  const remote = await readHouseholdFile(store, entry.id);
  if (remote === null) return { kind: 'setup', entry };

  const stored = await loadKey(entry.id);
  if (stored && stored.salt === remote.file.kdf.salt) {
    try {
      const household = { id: entry.id, key: stored.key };
      const content = await decryptHousehold(household.key, remote.file);
      return { kind: 'ready', entry, household, synced: { ...content, sha: remote.sha, kdf: remote.file.kdf } };
    } catch (error) {
      if (!(error instanceof DecryptionError)) throw error;
    }
  }
  return { kind: 'unlock', entry, file: remote.file, sha: remote.sha };
};

const remember = (householdId: string, kdf: KdfParams, key: CryptoKey) =>
  storeKey({ householdId, salt: kdf.salt, key }).catch(() => undefined); // without IndexedDB the passphrase is asked each time

const UnlockForm = ({ entry, file, sha, onUnlocked }: {
  entry: RegistryEntry; file: HouseholdFile; sha: string; onUnlocked: (household: Household, synced: Synced) => void;
}) => {
  const [passphrase, setPassphrase] = useState('');
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string>();

  const submit = async (event: FormEvent) => {
    event.preventDefault();
    setBusy(true);
    setError(undefined);
    try {
      const key = await deriveKey(passphrase, file.kdf);
      const content = await decryptHousehold(key, file);
      await remember(entry.id, file.kdf, key);
      onUnlocked({ id: entry.id, key }, { ...content, sha, kdf: file.kdf });
    } catch (e) {
      setError(e instanceof DecryptionError ? 'Die Passphrase stimmt nicht.' : describeError(e));
    } finally {
      setBusy(false);
    }
  };

  return (
    <form className="card start-card" onSubmit={(e) => void submit(e)}>
      <h2>{entry.label} entsperren</h2>
      <p className="muted">Gib die Passphrase eures Haushalts ein. Dieses Gerät merkt sie sich danach.</p>
      <label className="field">
        <span className="field__label">Passphrase</span>
        <input type="password" autoComplete="current-password" value={passphrase} onChange={(e) => setPassphrase(e.target.value)} autoFocus />
      </label>
      <button type="submit" className="button button--primary" disabled={busy || passphrase === ''}>
        {busy ? 'Prüfe …' : 'Entsperren'}
      </button>
      {error && <p className="banner banner--error" role="alert">{error}</p>}
    </form>
  );
};

const SetupForm = ({ entry, store, onCreated, onExists }: {
  entry: RegistryEntry; store: DataStore; onCreated: (household: Household, synced: Synced) => void; onExists: () => void;
}) => {
  const [passphrase, setPassphrase] = useState('');
  const [repeat, setRepeat] = useState('');
  const [examples, setExamples] = useState(true);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string>();
  const tooShort = passphrase.length < MIN_PASSPHRASE;
  const mismatch = repeat !== '' && repeat !== passphrase;

  const submit = async (event: FormEvent) => {
    event.preventDefault();
    if (tooShort || passphrase !== repeat) return;
    setBusy(true);
    setError(undefined);
    try {
      const kdf = newKdfParams();
      const key = await deriveKey(passphrase, kdf);
      const household = { id: entry.id, key };
      const synced = await createHousehold(store, household, kdf, examples ? createExamplePlan() : createEmptyPlan(), new Date());
      await remember(entry.id, kdf, key);
      onCreated(household, synced);
    } catch (e) {
      if (e instanceof ConflictError) onExists(); // someone else set it up meanwhile: unlock instead
      else setError(describeError(e));
    } finally {
      setBusy(false);
    }
  };

  return (
    <form className="card start-card setup" onSubmit={(e) => void submit(e)}>
      <h2>{entry.label} einrichten</h2>
      <p className="muted">
        Wählt eine Passphrase für euren Haushalt. Damit wird euer Plan verschlüsselt, bevor er gespeichert wird –
        ohne sie kann ihn niemand lesen, auch nicht der Admin. Wer sie vergisst, kommt nicht mehr an die Daten:
        Legt sie in einem Passwortmanager ab.
      </p>
      <label className={`field${passphrase !== '' && tooShort ? ' field--invalid' : ''}`}>
        <span className="field__label">Passphrase (mindestens {MIN_PASSPHRASE} Zeichen, z. B. vier Wörter)</span>
        <input type="password" autoComplete="new-password" value={passphrase} onChange={(e) => setPassphrase(e.target.value)} autoFocus />
      </label>
      <label className={`field${mismatch ? ' field--invalid' : ''}`}>
        <span className="field__label">Passphrase wiederholen</span>
        <input type="password" autoComplete="new-password" value={repeat} onChange={(e) => setRepeat(e.target.value)} />
        {mismatch && <span className="field__error">Stimmt nicht überein</span>}
      </label>
      <label className="checkbox">
        <input type="checkbox" checked={examples} onChange={(e) => setExamples(e.target.checked)} />
        Mit Beispielgerichten starten
      </label>
      <button type="submit" className="button button--primary" disabled={busy || tooShort || passphrase !== repeat}>
        {busy ? 'Richte ein …' : 'Haushalt einrichten'}
      </button>
      {error && <p className="banner banner--error" role="alert">{error}</p>}
    </form>
  );
};

/** From the device's access to an open household. */
export const HouseholdGate = ({ access, onLeave }: GateProps) => {
  const [store] = useState(() => openDataStore(access.token));
  const [phase, setPhase] = useState<Phase>({ kind: 'loading' });

  const check = useCallback(() => {
    setPhase({ kind: 'loading' });
    resolve(store, access).then(setPhase, (error: unknown) => setPhase({
      kind: 'error',
      message: describeError(error),
      accessProblem: error instanceof Error && error.name === 'AccessError',
    }));
  }, [store, access]);

  useEffect(check, [check]);

  if (phase.kind === 'ready') {
    return <Workspace store={store} access={access} label={phase.entry.label} household={phase.household} initial={phase.synced} onLeave={onLeave} />;
  }

  const ready = (entry: RegistryEntry) => (household: Household, synced: Synced) => setPhase({ kind: 'ready', entry, household, synced });

  return (
    <main className="app app--narrow">
      <header className="header"><h1>Mahlzeitenplan</h1></header>
      {phase.kind === 'loading' && <p className="muted">Lade …</p>}
      {phase.kind === 'error' && (
        <section className="card start-card">
          <h2>Das hat nicht geklappt</h2>
          <p className="banner banner--error" role="alert">{phase.message}</p>
          <div className="button-row">
            <button type="button" className="button button--primary" onClick={check}>Erneut versuchen</button>
            <button type="button" className="button button--ghost" onClick={onLeave}>
              {phase.accessProblem ? 'Anderen Einladungslink verwenden' : 'Zurück'}
            </button>
          </div>
        </section>
      )}
      {phase.kind === 'setup' && <SetupForm entry={phase.entry} store={store} onCreated={ready(phase.entry)} onExists={check} />}
      {phase.kind === 'unlock' && <UnlockForm entry={phase.entry} file={phase.file} sha={phase.sha} onUnlocked={ready(phase.entry)} />}
    </main>
  );
};
