import { base64ToBytes, bytesToBase64, fromUtf8, randomBytes, utf8 } from './encoding';

/**
 * End-to-end encryption of a household's plan, done in the browser.
 * The key is derived from the household's passphrase (PBKDF2-SHA-256) and
 * never leaves the device; GitHub only ever stores ciphertext.
 * AES-GCM also detects any change to the ciphertext.
 */

export const DEFAULT_ITERATIONS = 600_000;

export interface KdfParams {
  name: 'PBKDF2';
  hash: 'SHA-256';
  iterations: number;
  /** base64, 16 random bytes */
  salt: string;
}

export interface Encrypted {
  /** base64, 12 random bytes */
  iv: string;
  /** base64 */
  data: string;
}

/** Thrown when the passphrase is wrong or the ciphertext was altered. */
export class DecryptionError extends Error {
  constructor() {
    super('Entschlüsseln fehlgeschlagen: Passphrase falsch oder Daten verändert');
    this.name = 'DecryptionError';
  }
}

export const newKdfParams = (iterations = DEFAULT_ITERATIONS): KdfParams => ({
  name: 'PBKDF2',
  hash: 'SHA-256',
  iterations,
  salt: bytesToBase64(randomBytes(16)),
});

/** Derives the AES key. It is not extractable: once stored on a device, it cannot be read out again. */
export const deriveKey = async (passphrase: string, kdf: KdfParams): Promise<CryptoKey> => {
  const material = await crypto.subtle.importKey('raw', utf8(passphrase.normalize('NFC')), 'PBKDF2', false, ['deriveKey']);
  return crypto.subtle.deriveKey(
    { name: 'PBKDF2', hash: kdf.hash, iterations: kdf.iterations, salt: base64ToBytes(kdf.salt) },
    material,
    { name: 'AES-GCM', length: 256 },
    false,
    ['encrypt', 'decrypt'],
  );
};

/** `context` is bound to the ciphertext: decrypting it in another context fails. */
export const encryptText = async (key: CryptoKey, text: string, context: string): Promise<Encrypted> => {
  const iv = randomBytes(12);
  const data = await crypto.subtle.encrypt({ name: 'AES-GCM', iv, additionalData: utf8(context) }, key, utf8(text));
  return { iv: bytesToBase64(iv), data: bytesToBase64(new Uint8Array(data)) };
};

export const decryptText = async (key: CryptoKey, encrypted: Encrypted, context: string): Promise<string> => {
  try {
    const plain = await crypto.subtle.decrypt(
      { name: 'AES-GCM', iv: base64ToBytes(encrypted.iv), additionalData: utf8(context) },
      key,
      base64ToBytes(encrypted.data),
    );
    return fromUtf8(plain);
  } catch {
    throw new DecryptionError();
  }
};
