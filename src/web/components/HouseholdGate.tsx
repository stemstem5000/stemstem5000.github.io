import { useCallback, useEffect, useState, type FormEvent } from 'react';
import { createEmptyPlan, createExamplePlan } from '../../domain';
import { DecryptionError, deriveKey, newKdfParams, type KdfParams } from '../../storage/crypto';
import { ConflictError, type DataStore } from '../../storage/github';
import { householdPath, InvalidHouseholdFileError, parseHouseholdFile, type HouseholdFile } from '../../storage/householdFile';
import {
  createHousehold,
  findRestorable,
  openHouseholdFile,
  restoreHousehold,
  RollbackError,
  type Household,
  type Synced,
} from '../../storage/householdSync';
import { loadRegistry, type RegistryEntry } from '../../storage/registry';
import { ADMIN_PUBLIC_KEY, openDataStore } from '../config';
import { clearKey, loadCachedRegistry, loadKey, loadSeenRevision, storeCachedRegistry, storeKey, type DeviceAccess } from '../device';
import { describeError } from '../errors';
import { Workspace } from './Workspace';

type Phase =
  | { kind: 'loading' }
  | { kind: 'error'; message: string; accessProblem: boolean }
  | { kind: 'setup'; entry: RegistryEntry }
  | { kind: 'unlock'; entry: RegistryEntry; file: HouseholdFile; sha: string }
  | { kind: 'damaged'; entry: RegistryEntry; damage: Damage; sha: string | null }
  | { kind: 'ready'; entry: RegistryEntry; household: Household; synced: Synced };

interface GateProps {
  access: DeviceAccess;
  /** Log out on this device. */
  onLeave: () => void;
  /** Back to the start page, staying logged in. */
  onHome: () => void;
}

export const MIN_PASSPHRASE = 10;

/**
 * What is wrong with the household's file. Anyone with a token for the data
 * repository can delete or overwrite it; the history still holds the real versions.
 */
type Damage =
  | 'deleted' // the file is gone
  | 'invalid' // the file is not a household file
  | 'foreign' // the file does not open with the key this device remembers
  | 'rollback'; // the file is older than a version this device has seen

const DAMAGE_TEXT: Record<Damage, string> = {
  deleted: 'Die Datei eures Haushalts wurde aus dem Repository gelöscht.',
  invalid: 'Die Datei eures Haushalts im Repository ist beschädigt.',
  foreign: 'Die Datei eures Haushalts lässt sich mit dem auf diesem Gerät gespeicherten Schlüssel nicht mehr öffnen – sie wurde ersetzt.',
  rollback: 'Im Repository liegt eine ältere Version eures Plans als die, die dieses Gerät schon kannte – jemand hat sie zurückgesetzt.',
};

/** Checks the household against the signed registry, then sets it up, unlocks it or opens it. */
const resolve = async (store: DataStore, access: DeviceAccess): Promise<Phase> => {
  if (ADMIN_PUBLIC_KEY === null) {
    return { kind: 'error', message: 'Die App ist noch nicht fertig eingerichtet: Der Admin-Schlüssel fehlt.', accessProblem: false };
  }
  const registry = await loadRegistry(store, ADMIN_PUBLIC_KEY, loadCachedRegistry());
  if (registry === null) return { kind: 'error', message: 'Es gibt noch kein Haushaltsverzeichnis.', accessProblem: false };
  storeCachedRegistry(registry.text);
  const entry = registry.households.find((h) => h.id === access.householdId);
  if (entry === undefined) {
    return { kind: 'error', message: 'Dieser Haushalt ist nicht (mehr) freigegeben. Bitte um einen neuen Einladungslink.', accessProblem: true };
  }

  const path = householdPath(entry.id);
  const remote = await store.read(path);
  if (remote === null) {
    const everExisted = (await store.history(path)).length > 0;
    return everExisted ? { kind: 'damaged', entry, damage: 'deleted', sha: null } : { kind: 'setup', entry };
  }
  let file: HouseholdFile;
  try {
    file = parseHouseholdFile(remote.text, entry.id);
  } catch (error) {
    if (error instanceof InvalidHouseholdFileError) return { kind: 'damaged', entry, damage: 'invalid', sha: remote.sha };
    throw error;
  }

  const stored = await loadKey(entry.id);
  if (!stored) return { kind: 'unlock', entry, file, sha: remote.sha };
  // This device opened the household before: the file must still open with the same key and must not be older.
  if (stored.salt !== file.kdf.salt) return { kind: 'damaged', entry, damage: 'foreign', sha: remote.sha };
  try {
    const household = { id: entry.id, key: stored.key };
    const synced = await openHouseholdFile(household, file, remote.sha, loadSeenRevision(entry.id, file.kdf.salt));
    return { kind: 'ready', entry, household, synced };
  } catch (error) {
    if (error instanceof DecryptionError) return { kind: 'damaged', entry, damage: 'foreign', sha: remote.sha };
    if (error instanceof RollbackError) return { kind: 'damaged', entry, damage: 'rollback', sha: remote.sha };
    throw error;
  }
};

const remember = (householdId: string, kdf: KdfParams, key: CryptoKey) =>
  storeKey({ householdId, salt: kdf.salt, key }).catch(() => undefined); // without IndexedDB the passphrase is asked each time

const UnlockForm = ({ entry, file, sha, onUnlocked, onRollback, onRepair }: {
  entry: RegistryEntry; file: HouseholdFile; sha: string; onUnlocked: (household: Household, synced: Synced) => void; onRollback: () => void; onRepair: () => void;
}) => {
  const [failed, setFailed] = useState(false);
  const [passphrase, setPassphrase] = useState('');
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string>();

  const submit = async (event: FormEvent) => {
    event.preventDefault();
    setBusy(true);
    setError(undefined);
    try {
      const key = await deriveKey(passphrase, file.kdf);
      const household = { id: entry.id, key };
      try {
        const synced = await openHouseholdFile(household, file, sha, loadSeenRevision(entry.id, file.kdf.salt));
        await remember(entry.id, file.kdf, key);
        onUnlocked(household, synced);
      } catch (e) {
        if (!(e instanceof RollbackError)) throw e;
        await remember(entry.id, file.kdf, key); // the passphrase is right; the repair needs the key
        onRollback();
      }
    } catch (e) {
      if (e instanceof DecryptionError) setFailed(true);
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
      {failed && (
        <p className="muted">
          Sicher, dass die Passphrase stimmt? Dann wurde die Datei vielleicht ersetzt.{' '}
          <button type="button" className="link-button" onClick={onRepair}>Aus dem Verlauf wiederherstellen</button>
        </p>
      )}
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

/** Brings back the newest genuine version from the repository's history. */
const RepairForm = ({ entry, damage, sha, store, onRepaired, onUnlockInstead, onSetupInstead, onRetry }: {
  entry: RegistryEntry; damage: Damage; sha: string | null; store: DataStore;
  onRepaired: (household: Household, synced: Synced) => void;
  onUnlockInstead: () => void; onSetupInstead: () => void; onRetry: () => void;
}) => {
  const [stored, setStored] = useState<Awaited<ReturnType<typeof loadKey>> | null>(null);
  const [passphrase, setPassphrase] = useState('');
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string>();
  const [nothingFound, setNothingFound] = useState(false);

  useEffect(() => {
    void loadKey(entry.id).then((key) => setStored(key));
  }, [entry.id]);

  const needsPassphrase = stored === undefined;

  const restore = async (event: FormEvent) => {
    event.preventDefault();
    setBusy(true);
    setError(undefined);
    setNothingFound(false);
    try {
      const keyFor = async (kdf: KdfParams) => {
        if (stored && stored.salt === kdf.salt) return stored.key;
        return passphrase === '' ? null : deriveKey(passphrase, kdf);
      };
      const found = await findRestorable(store, entry.id, keyFor);
      if (found === null) {
        setNothingFound(true);
        return;
      }
      const synced = await restoreHousehold(store, found, sha);
      await remember(entry.id, found.kdf, found.household.key);
      onRepaired(found.household, synced);
    } catch (e) {
      if (e instanceof ConflictError) onRetry(); // changed meanwhile: look again
      else setError(describeError(e));
    } finally {
      setBusy(false);
    }
  };

  return (
    <form className="card start-card stack" onSubmit={(e) => void restore(e)}>
      <h2>{entry.label}: Daten wiederherstellen</h2>
      <p className="banner banner--error" role="alert">{DAMAGE_TEXT[damage]}</p>
      <p className="muted">
        Jemand mit Zugang zum Daten-Repository hat das getan – lesen konnte er euren Plan nicht. Jede gespeicherte
        Version ist im Verlauf erhalten: Die App sucht die neuste, die sich mit eurem Schlüssel öffnen lässt, und
        macht sie wieder zur aktuellen. Sag dem Admin Bescheid.
      </p>
      {stored !== null && needsPassphrase && (
        <label className="field">
          <span className="field__label">Passphrase eures Haushalts</span>
          <input type="password" autoComplete="current-password" value={passphrase} onChange={(e) => setPassphrase(e.target.value)} autoFocus />
        </label>
      )}
      <div className="button-row">
        <button type="submit" className="button button--primary" disabled={busy || stored === null || (needsPassphrase && passphrase === '')}>
          {busy ? 'Suche im Verlauf …' : 'Neuste gültige Version wiederherstellen'}
        </button>
        {damage === 'foreign' && (
          <button type="button" className="button button--ghost" onClick={onUnlockInstead}>Mit Passphrase entsperren</button>
        )}
      </div>
      {nothingFound && (
        <div className="banner banner--error" role="alert">
          <p>
            Im Verlauf ist keine Version, die sich {needsPassphrase ? 'mit dieser Passphrase' : 'mit dem Schlüssel dieses Geräts'} öffnen lässt.
          </p>
          {damage === 'deleted' && (
            <button type="button" className="button" onClick={onSetupInstead}>Haushalt neu einrichten</button>
          )}
        </div>
      )}
      {error && <p className="banner banner--error" role="alert">{error}</p>}
    </form>
  );
};

/** From the device's access to an open household. */
export const HouseholdGate = ({ access, onLeave, onHome }: GateProps) => {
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
    return <Workspace store={store} access={access} label={phase.entry.label} household={phase.household} initial={phase.synced} onLeave={onLeave} onHome={onHome} />;
  }

  /** The file was replaced but the user knows its passphrase: forget this device's key and ask for it. */
  const unlockInstead = async (entry: RegistryEntry) => {
    await clearKey(entry.id);
    check();
  };

  const ready = (entry: RegistryEntry) => (household: Household, synced: Synced) => setPhase({ kind: 'ready', entry, household, synced });

  return (
    <main className="app app--narrow">
      <header className="header">
        <div className="header__title">
          <button type="button" className="button button--ghost" onClick={onHome}>← Start</button>
          <h1>Mahlzeitenplan</h1>
        </div>
      </header>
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
      {phase.kind === 'unlock' && (
        <UnlockForm entry={phase.entry} file={phase.file} sha={phase.sha} onUnlocked={ready(phase.entry)}
          onRollback={() => setPhase({ kind: 'damaged', entry: phase.entry, damage: 'rollback', sha: phase.sha })}
          onRepair={() => setPhase({ kind: 'damaged', entry: phase.entry, damage: 'foreign', sha: phase.sha })} />
      )}
      {phase.kind === 'damaged' && (
        <RepairForm key={`${phase.damage}|${phase.sha}`} entry={phase.entry} damage={phase.damage} sha={phase.sha} store={store}
          onRepaired={ready(phase.entry)} onRetry={check}
          onSetupInstead={() => setPhase({ kind: 'setup', entry: phase.entry })}
          onUnlockInstead={() => void unlockInstead(phase.entry)} />
      )}
    </main>
  );
};
