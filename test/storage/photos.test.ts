import { describe, expect, it } from 'vitest';
import { validateMealPlan } from '../../src/domain';
import { DecryptionError, deriveKey, newKdfParams } from '../../src/storage/crypto';
import { memoryStore } from '../../src/storage/github';
import { createDocument, parseDocument, referencedPhotoIds, serializeDocument } from '../../src/storage/planDocument';
import { decryptPhoto, encryptPhoto, InvalidPhotoError, photoPath, readSharedPhoto, writeSharedPhoto } from '../../src/storage/photos';
import { testPlan } from '../fixtures';

const HOUSEHOLD = '0123456789abcdef';
const PHOTO = 'data:image/jpeg;base64,/9j/4AAQSkZJRg==';
const key = () => deriveKey('eine lange passphrase', newKdfParams(1000));

describe('meals saved before recipes and photos existed', () => {
  it('get an empty recipe and no photo', () => {
    const plan = testPlan;
    const old = { ...plan, meals: plan.meals.map(({ recipe: _r, photoId: _p, ...rest }) => rest) };
    const result = validateMealPlan(old);
    expect(result.ok).toBe(true);
    if (result.ok) expect(result.plan.meals.every((m) => m.recipe === '' && m.photoId === null)).toBe(true);
  });
});

describe('photos in the local file', () => {
  it('are written with the document and read back', () => {
    const plan = testPlan;
    const withPhoto = { ...plan, meals: plan.meals.map((m, i) => (i === 0 ? { ...m, photoId: 'aaaaaaaaaaaaaaaa' } : m)) };
    const doc = createDocument('Test', withPhoto, 'Neu', new Date('2026-12-14T10:00:00Z'));
    expect(referencedPhotoIds(doc)).toEqual(['aaaaaaaaaaaaaaaa']);
    const read = parseDocument(serializeDocument(doc, { aaaaaaaaaaaaaaaa: PHOTO }));
    expect(read.photos).toEqual({ aaaaaaaaaaaaaaaa: PHOTO });
    // Without photos (e.g. the working copy in local storage) the key is left out entirely.
    expect(serializeDocument(read, {})).not.toContain('photos');
  });

  it('rejects anything that is not an image', () => {
    const doc = createDocument('Test', testPlan, 'Neu', new Date('2026-12-14T10:00:00Z'));
    const text = serializeDocument(doc, { aaaaaaaaaaaaaaaa: 'data:text/html;base64,PHNjcmlwdD4=' });
    expect(() => parseDocument(text)).toThrow();
  });
});

describe('shared photos', () => {
  it('are stored encrypted and read back', async () => {
    const store = memoryStore();
    const k = await key();
    const id = await writeSharedPhoto(store, k, HOUSEHOLD, PHOTO);
    const stored = store.files.get(photoPath(HOUSEHOLD, id))!.at(-1)!.text;
    expect(stored).not.toContain('/9j/');
    expect(await readSharedPhoto(store, k, HOUSEHOLD, id)).toBe(PHOTO);
    expect(await readSharedPhoto(store, k, HOUSEHOLD, 'bbbbbbbbbbbbbbbb')).toBeNull();
  });

  it('do not open with another key or under another id', async () => {
    const k = await key();
    const text = await encryptPhoto(k, HOUSEHOLD, 'aaaaaaaaaaaaaaaa', PHOTO);
    await expect(decryptPhoto(await key(), HOUSEHOLD, 'aaaaaaaaaaaaaaaa', text)).rejects.toBeInstanceOf(DecryptionError);
    await expect(decryptPhoto(k, HOUSEHOLD, 'bbbbbbbbbbbbbbbb', text)).rejects.toBeInstanceOf(InvalidPhotoError);
    const swapped = text.replace(/"photoId":"a+"/, '"photoId":"bbbbbbbbbbbbbbbb"');
    await expect(decryptPhoto(k, HOUSEHOLD, 'bbbbbbbbbbbbbbbb', swapped)).rejects.toBeInstanceOf(DecryptionError);
  });
});
