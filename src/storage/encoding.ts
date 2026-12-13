/** Conversions between text, bytes and base64, as needed for the GitHub API and encryption. */

const encoder = new TextEncoder();
const decoder = new TextDecoder();

export const utf8 = (text: string): Uint8Array<ArrayBuffer> => encoder.encode(text);
export const fromUtf8 = (bytes: BufferSource): string => decoder.decode(bytes);

export const bytesToBase64 = (bytes: Uint8Array): string => {
  let binary = '';
  for (let i = 0; i < bytes.length; i += 0x8000) binary += String.fromCharCode(...bytes.subarray(i, i + 0x8000));
  return btoa(binary);
};

/** Accepts base64 with line breaks, as the GitHub API returns it. */
export const base64ToBytes = (base64: string): Uint8Array<ArrayBuffer> =>
  Uint8Array.from(atob(base64.replace(/\s/g, '')), (c) => c.charCodeAt(0));

export const textToBase64 = (text: string): string => bytesToBase64(utf8(text));
export const base64ToText = (base64: string): string => fromUtf8(base64ToBytes(base64));

/** URL-safe base64 without padding, for links. */
export const toBase64Url = (text: string): string =>
  textToBase64(text).replace(/\+/g, '-').replace(/\//g, '_').replace(/=+$/, '');

export const fromBase64Url = (value: string): string => {
  const base64 = value.replace(/-/g, '+').replace(/_/g, '/');
  return base64ToText(base64 + '='.repeat((4 - (base64.length % 4)) % 4));
};

export const randomBytes = (length: number): Uint8Array<ArrayBuffer> => crypto.getRandomValues(new Uint8Array(length));

export const randomHex = (length: number): string =>
  [...randomBytes(length)].map((b) => b.toString(16).padStart(2, '0')).join('');
