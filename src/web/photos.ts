import { createContext, useContext, useEffect, useState } from 'react';
import type { DataStore } from '../storage/github';
import type { Household } from '../storage/householdSync';
import { isPhotoDataUrl, newPhotoId, readSharedPhoto, writeSharedPhoto } from '../storage/photos';
import { readPublicPhoto } from '../storage/publicRecipes';

/**
 * Photos in the browser: shrinking a chosen picture, a cache on this device
 * and where each storage mode keeps them. Components only see a PhotoSource.
 */

export interface PhotoSource {
  /** The photo as data URL; null if it no longer exists. */
  load(photoId: string): Promise<string | null>;
  /** Stores a new photo and returns its id. */
  add(dataUrl: string): Promise<string>;
}

// Shrinking: phone photos are several MB; a dish needs far less.

const MAX_SIDE = 1200;
/** Keeps one photo well below the 1 MB GitHub returns in one piece, even after encryption. */
const MAX_DATA_URL_LENGTH = 450_000;

export const shrinkImage = async (file: Blob): Promise<string> => {
  let bitmap: ImageBitmap;
  try {
    bitmap = await createImageBitmap(file);
  } catch {
    throw new Error('Das Bild konnte nicht gelesen werden. Versuche ein JPEG oder PNG.');
  }
  try {
    for (let side = MAX_SIDE, quality = 0.82; ; side = Math.round(side * 0.8), quality = Math.max(0.6, quality - 0.06)) {
      const scale = Math.min(1, side / Math.max(bitmap.width, bitmap.height));
      const canvas = document.createElement('canvas');
      canvas.width = Math.max(1, Math.round(bitmap.width * scale));
      canvas.height = Math.max(1, Math.round(bitmap.height * scale));
      const context = canvas.getContext('2d');
      if (!context) throw new Error('Bilder werden in diesem Browser nicht unterstützt.');
      context.fillStyle = '#fff'; // transparent PNGs get a white background in the JPEG
      context.fillRect(0, 0, canvas.width, canvas.height);
      context.drawImage(bitmap, 0, 0, canvas.width, canvas.height);
      const dataUrl = canvas.toDataURL('image/jpeg', quality);
      if (dataUrl.length <= MAX_DATA_URL_LENGTH || side < 300) return dataUrl;
    }
  } finally {
    bitmap.close();
  }
};

// Cache on this device (IndexedDB): photos open quickly and the local mode keeps its photos here while a file is open.

const DB_NAME = 'meal-plan-photos';
const STORE = 'photos';

const openDb = (): Promise<IDBDatabase> => new Promise((resolve, reject) => {
  const request = indexedDB.open(DB_NAME, 1);
  request.onupgradeneeded = () => request.result.createObjectStore(STORE);
  request.onsuccess = () => resolve(request.result);
  request.onerror = () => reject(request.error);
});

const run = async <T>(mode: IDBTransactionMode, action: (store: IDBObjectStore) => IDBRequest): Promise<T> => {
  const db = await openDb();
  try {
    return await new Promise<T>((resolve, reject) => {
      const request = action(db.transaction(STORE, mode).objectStore(STORE));
      request.onsuccess = () => resolve(request.result as T);
      request.onerror = () => reject(request.error);
    });
  } finally {
    db.close();
  }
};

export const cachedPhoto = async (photoId: string): Promise<string | null> => {
  try {
    const value = await run<unknown>('readonly', (s) => s.get(photoId));
    return isPhotoDataUrl(value) ? value : null;
  } catch {
    return null;
  }
};

export const cachePhoto = (photoId: string, dataUrl: string): Promise<void> =>
  run('readwrite', (s) => s.put(dataUrl, photoId)).then(() => undefined, () => undefined);

/** The photos with these ids that are on this device. */
export const cachedPhotos = async (photoIds: string[]): Promise<Record<string, string>> => {
  const photos: Record<string, string> = {};
  for (const id of photoIds) {
    const dataUrl = await cachedPhoto(id);
    if (dataUrl) photos[id] = dataUrl;
  }
  return photos;
};

export const cachePhotos = async (photos: Record<string, string> | undefined): Promise<void> => {
  for (const [id, dataUrl] of Object.entries(photos ?? {})) await cachePhoto(id, dataUrl);
};

// The two storage modes.

/** Local mode: photos stay on this device until the file is saved, which writes them into it. */
export const localPhotoSource: PhotoSource = {
  load: cachedPhoto,
  add: async (dataUrl) => {
    const id = newPhotoId();
    await run('readwrite', (s) => s.put(dataUrl, id)); // must not fail silently: the photo exists nowhere else yet
    return id;
  },
};

/** Shared mode: encrypted files in the data repository, cached on the device. */
export const sharedPhotoSource = (store: DataStore, household: Household): PhotoSource => ({
  load: async (photoId) => {
    const cached = await cachedPhoto(photoId);
    if (cached) return cached;
    // A photo of the household, or else of a published recipe it imported.
    const dataUrl = await readSharedPhoto(store, household.key, household.id, photoId) ?? await readPublicPhoto(store, photoId);
    if (dataUrl) void cachePhoto(photoId, dataUrl);
    return dataUrl;
  },
  add: async (dataUrl) => {
    const id = await writeSharedPhoto(store, household.key, household.id, dataUrl);
    void cachePhoto(id, dataUrl);
    return id;
  },
});

/** All photos the plan refers to, e.g. for a downloaded copy; missing ones are left out. */
export const collectPhotos = async (source: PhotoSource, photoIds: string[]): Promise<Record<string, string>> => {
  const photos: Record<string, string> = {};
  await Promise.all(photoIds.map(async (id) => {
    const dataUrl = await source.load(id).catch(() => null);
    if (dataUrl) photos[id] = dataUrl;
  }));
  return photos;
};

// For components.

export const PhotoContext = createContext<PhotoSource>(localPhotoSource);

export const usePhotoSource = (): PhotoSource => useContext(PhotoContext);

/** Loaded photos for this page, so lists and dialogs do not ask twice. */
const memory = new Map<string, Promise<string | null>>();

export type PhotoState = { kind: 'none' } | { kind: 'loading' } | { kind: 'ready'; url: string } | { kind: 'missing' };

export const usePhoto = (photoId: string | null): PhotoState => {
  const source = usePhotoSource();
  const [state, setState] = useState<PhotoState>(photoId ? { kind: 'loading' } : { kind: 'none' });

  useEffect(() => {
    if (!photoId) {
      setState({ kind: 'none' });
      return;
    }
    let current = true;
    setState({ kind: 'loading' });
    let pending = memory.get(photoId);
    if (!pending) {
      pending = source.load(photoId).catch(() => null);
      memory.set(photoId, pending);
      // A failed load (e.g. offline) is tried again next time.
      void pending.then((url) => { if (url === null) memory.delete(photoId); });
    }
    void pending.then((url) => {
      if (current) setState(url ? { kind: 'ready', url } : { kind: 'missing' });
    });
    return () => { current = false; };
  }, [photoId, source]);

  return state;
};

/** Remembers a photo just added, so it shows at once. */
export const rememberPhoto = (photoId: string, dataUrl: string): void => {
  memory.set(photoId, Promise.resolve(dataUrl));
};
