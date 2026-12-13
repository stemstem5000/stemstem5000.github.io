import { fromBase64Url, toBase64Url } from '../storage/encoding';

/**
 * A request to join the shared plan. A new household has no token yet and
 * cannot write to the data repository, so the request travels as a link the
 * person sends to the admin (e.g. via Signal). Opening it shows the admin area
 * with everything filled in. It holds no secret; the admin decides.
 */

export interface HouseholdRequest {
  /** Becomes the household's name in the registry. */
  name: string;
  /** Who is asking, so the admin knows them. */
  message: string;
}

export const MAX_REQUEST_NAME = 100;
export const MAX_REQUEST_MESSAGE = 500;

const REQUEST_PREFIX = '#request=';

export const requestLink = (request: HouseholdRequest, base: string): string =>
  `${base}${REQUEST_PREFIX}${toBase64Url(JSON.stringify({ n: request.name.trim(), m: request.message.trim() }))}`;

/** Reads a request link or just its fragment; undefined if it is none. */
export const parseRequest = (text: string): HouseholdRequest | undefined => {
  const index = text.indexOf(REQUEST_PREFIX);
  if (index < 0) return undefined;
  try {
    const raw = JSON.parse(fromBase64Url(text.slice(index + REQUEST_PREFIX.length).trim())) as { n?: unknown; m?: unknown };
    const name = typeof raw.n === 'string' ? raw.n.trim() : '';
    const message = typeof raw.m === 'string' ? raw.m.trim() : '';
    if (name === '' || name.length > MAX_REQUEST_NAME || message.length > MAX_REQUEST_MESSAGE) return undefined;
    return { name, message };
  } catch {
    return undefined;
  }
};
