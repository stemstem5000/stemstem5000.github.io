import { PHOTO_ID } from '../domain';
import { decryptText, encryptText } from './crypto';
import { randomHex } from './encoding';
import type { DataStore } from './github';

/**
 * Photos of dishes. They are kept apart from the plan, so the plan stays
 * small and quick to save: a photo is written once under a new id and never
 * changed; a meal only refers to it by id. Replacing a photo means a new id.
 */

/** A photo as the browser shows it: a JPEG, PNG or WebP image as data URL. */
export const PHOTO_DATA_URL = /^data:image\/(jpeg|png|webp);base64,[A-Za-z0-9+/]+={0,2}$/;

export const isPhotoDataUrl = (value: unknown): value is string => typeof value === 'string' && PHOTO_DATA_URL.test(value);

export const newPhotoId = (): string => randomHex(8);

export class InvalidPhotoError extends Error {
  constructor(message = 'Das Foto ist beschädigt oder kein Bild.') {
    super(message);
    this.name = 'InvalidPhotoError';
  }
}

// Shared mode: one encrypted file per photo in the data repository.

const PHOTO_FORMAT = 'meal-plan-photo';
const PHOTO_FORMAT_VERSION = 1;

export const photoPath = (householdId: string, photoId: string): string => `photos/${householdId}/${photoId}.json`;

/** Bound to household and photo: a photo file copied elsewhere or swapped with another does not open. */
const context = (householdId: string, photoId: string) => `${PHOTO_FORMAT}:v${PHOTO_FORMAT_VERSION}:${householdId}:${photoId}`;

export const encryptPhoto = async (key: CryptoKey, householdId: string, photoId: string, dataUrl: string): Promise<string> => {
  if (!PHOTO_ID.test(photoId) || !isPhotoDataUrl(dataUrl)) throw new InvalidPhotoError();
  const encrypted = await encryptText(key, dataUrl, context(householdId, photoId));
  return `${JSON.stringify({ format: PHOTO_FORMAT, formatVersion: PHOTO_FORMAT_VERSION, householdId, photoId, cipher: { name: 'AES-GCM', iv: encrypted.iv }, data: encrypted.data })}\n`;
};

/** Throws DecryptionError for a wrong key or altered file, InvalidPhotoError for anything else that is wrong. */
export const decryptPhoto = async (key: CryptoKey, householdId: string, photoId: string, text: string): Promise<string> => {
  let raw: { format?: unknown; formatVersion?: unknown; householdId?: unknown; photoId?: unknown; cipher?: { iv?: unknown }; data?: unknown };
  try {
    raw = JSON.parse(text) as typeof raw;
  } catch {
    throw new InvalidPhotoError();
  }
  if (raw.format !== PHOTO_FORMAT || raw.formatVersion !== PHOTO_FORMAT_VERSION || raw.householdId !== householdId
    || raw.photoId !== photoId || typeof raw.cipher?.iv !== 'string' || typeof raw.data !== 'string') {
    throw new InvalidPhotoError();
  }
  const dataUrl = await decryptText(key, { iv: raw.cipher.iv, data: raw.data }, context(householdId, photoId));
  if (!isPhotoDataUrl(dataUrl)) throw new InvalidPhotoError();
  return dataUrl;
};

/** Writes a new photo. Photos are never overwritten, so there is no version to pass. */
export const writeSharedPhoto = async (store: DataStore, key: CryptoKey, householdId: string, dataUrl: string): Promise<string> => {
  const photoId = newPhotoId();
  await store.write(photoPath(householdId, photoId), await encryptPhoto(key, householdId, photoId, dataUrl), null, `Foto für Haushalt ${householdId}`);
  return photoId;
};

/** Null if the photo is not in the repository (any more). */
export const readSharedPhoto = async (store: DataStore, key: CryptoKey, householdId: string, photoId: string): Promise<string | null> => {
  if (!PHOTO_ID.test(photoId)) throw new InvalidPhotoError();
  const remote = await store.read(photoPath(householdId, photoId));
  return remote === null ? null : decryptPhoto(key, householdId, photoId, remote.text);
};
