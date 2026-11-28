import { ClientPicker } from './components/ClientPicker';
import { ClientWorkspace } from './components/ClientWorkspace';
import { useSelectedClient } from './useSelectedClient';

export const App = () => {
  const { clientId, select, clear } = useSelectedClient();
  return clientId === undefined ? (
    <ClientPicker onSelect={select} />
  ) : (
    <ClientWorkspace key={clientId} clientId={clientId} onSwitchClient={clear} />
  );
};
