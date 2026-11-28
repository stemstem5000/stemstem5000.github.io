import { useEffect, useState } from 'react';

/**
 * The selected client lives in the URL hash (#/mandant/<id>), so every
 * client's workspace can be bookmarked and the browser back button works.
 */
const PREFIX = '#/mandant/';

const readClientId = (): string | undefined =>
  window.location.hash.startsWith(PREFIX) ? decodeURIComponent(window.location.hash.slice(PREFIX.length)) : undefined;

export const useSelectedClient = () => {
  const [clientId, setClientId] = useState(readClientId);

  useEffect(() => {
    const onChange = () => setClientId(readClientId());
    window.addEventListener('hashchange', onChange);
    return () => window.removeEventListener('hashchange', onChange);
  }, []);

  return {
    clientId,
    select: (id: string) => (window.location.hash = `${PREFIX}${encodeURIComponent(id)}`),
    clear: () => (window.location.hash = ''),
  };
};
