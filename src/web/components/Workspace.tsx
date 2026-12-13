import { useEffect, useMemo, useState } from 'react';
import { applyRecipeUpdates, type MealPlan } from '../../domain';
import type { DataStore } from '../../storage/github';
import type { Household, Synced } from '../../storage/householdSync';
import { verifyRegistry, type RegistryEntry } from '../../storage/registry';
import { ADMIN_PUBLIC_KEY } from '../config';
import { inviteLink, loadCachedRegistry, type DeviceAccess } from '../device';
import { sharedPhotoSource, type PhotoSource } from '../photos';
import { PublicRecipesContext, usePublishChanges, usePublicRecipesSource } from '../publicRecipes';
import { useHousehold } from '../useHousehold';
import { downloadPlanCopy, PlanEditor } from './PlanEditor';
import { SyncBar } from './SyncBar';
import { VersionList } from './VersionList';

interface WorkspaceProps {
  store: DataStore;
  access: DeviceAccess;
  label: string;
  household: Household;
  initial: Synced;
  onLeave: () => void;
  onHome: () => void;
}

const DeviceCard = ({ access, label, plan, photos, onLeave }: { access: DeviceAccess; label: string; plan: MealPlan; photos: PhotoSource; onLeave: () => void }) => {
  const [showLink, setShowLink] = useState(false);
  const [copied, setCopied] = useState(false);
  const link = inviteLink(access);

  const copy = () => void navigator.clipboard.writeText(link).then(() => setCopied(true), () => setShowLink(true));

  return (
    <section className="card stack">
      <div>
        <h2>Weitere Person im Haushalt</h2>
        <p className="muted">
          Schicke diesen Link an jemanden aus eurem Haushalt (z. B. per Signal oder Threema). Er enthält den Zugangsschlüssel;
          die Passphrase sagst du ihr separat. Auf dem iPhone in der App vom Home-Bildschirm: Link unter «Einladung einfügen» einfügen.
        </p>
        <div className="button-row">
          <button type="button" className="button" onClick={copy}>{copied ? 'Kopiert ✓' : 'Einladungslink kopieren'}</button>
          <button type="button" className="button button--ghost" onClick={() => setShowLink((v) => !v)}>{showLink ? 'Verbergen' : 'Anzeigen'}</button>
        </div>
        {showLink && <textarea className="invite-link" readOnly rows={3} value={link} onFocus={(e) => e.target.select()} />}
      </div>
      <div>
        <h2>Sicherungskopie</h2>
        <p className="muted">Lädt den aktuellen Plan als unverschlüsselte JSON-Datei herunter. Sie lässt sich auf der Startseite als lokaler Plan öffnen.</p>
        <button type="button" className="button"
          onClick={() => void downloadPlanCopy(label, plan, photos)}>
          Kopie herunterladen
        </button>
      </div>
      <div>
        <h2>Dieses Gerät</h2>
        <p className="muted">Abmelden entfernt Zugangsschlüssel und Passphrase von diesem Gerät. Der Plan bleibt erhalten.</p>
        <button type="button" className="button button--ghost button--danger"
          onClick={() => window.confirm('Auf diesem Gerät abmelden? Zum erneuten Anmelden brauchst du den Einladungslink und die Passphrase.') && onLeave()}>
          Auf diesem Gerät abmelden
        </button>
      </div>
    </section>
  );
};

/** The households of the registry the gate checked a moment ago, for the names of the published recipes' authors. */
const useHouseholds = (): RegistryEntry[] => {
  const [households, setHouseholds] = useState<RegistryEntry[]>([]);
  useEffect(() => {
    const cached = loadCachedRegistry();
    if (ADMIN_PUBLIC_KEY === null || cached === null) return;
    verifyRegistry(ADMIN_PUBLIC_KEY, cached).then((r) => setHouseholds(r.households), () => undefined);
  }, []);
  return households;
};

/** Everything for one household: plan, meals, settings, versions and this device. */
export const Workspace = ({ store, access, label, household, initial, onLeave, onHome }: WorkspaceProps) => {
  const editor = useHousehold(store, household, initial);
  const { draft, edit, stepDone } = editor;
  const photos = useMemo(() => sharedPhotoSource(store, household), [store, household]);
  const households = useHouseholds();
  const publicRecipes = usePublishChanges(usePublicRecipesSource(store, household, households, photos), draft, editor.validation.ok, edit);

  // Imported recipes follow the newest version their household published.
  const { state } = publicRecipes;
  useEffect(() => {
    if (state.kind !== 'ready') return;
    const recipes = state.entries.map((e) => e.recipe);
    if (applyRecipeUpdates(draft, recipes) === draft) return;
    edit((plan) => applyRecipeUpdates(plan, recipes));
    stepDone();
  }, [state, draft, edit, stepDone]);

  return (
    <PublicRecipesContext.Provider value={publicRecipes}>
      <PlanEditor title={label} modeLabel="Gemeinsam" plan={draft} photos={photos} validation={editor.validation} onEdit={editor.edit}
        bar={<SyncBar editor={editor} />} invalidNote="Gespeichert wird erst, wenn alle Eingaben gültig sind:" onClose={onHome}
        onStepDone={stepDone}
        more={(
          <>
            <DeviceCard access={access} label={label} plan={draft} photos={photos} onLeave={onLeave} />
            <VersionList store={store} household={household} currentSha={editor.synced.sha}
              disabled={editor.status !== 'saved'} onRestore={editor.replace} />
          </>
        )} />
    </PublicRecipesContext.Provider>
  );
};
