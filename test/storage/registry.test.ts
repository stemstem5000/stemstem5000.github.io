import { describe, expect, it } from 'vitest';
import {
  generateAdminKeys,
  importPrivateKey,
  InvalidRegistryError,
  keysMatch,
  newHouseholdId,
  serializeRegistry,
  signRegistry,
  verifyRegistry,
} from '../../src/storage/registry';
import { fromBase64Url, toBase64Url } from '../../src/storage/encoding';

const entry = { id: newHouseholdId(), label: 'Familie A', createdAt: '2026-12-13T10:00:00.000Z' };

describe('household registry', () => {
  it('accepts a registry signed with the admin key', async () => {
    const keys = await generateAdminKeys();
    const privateKey = await importPrivateKey(JSON.stringify(keys.privateJwk));
    const text = serializeRegistry(await signRegistry(privateKey, [entry]));
    expect((await verifyRegistry(keys.publicJwk, text)).households).toEqual([entry]);
    expect(await keysMatch(privateKey, keys.publicJwk)).toBe(true);
  });

  it('rejects a registry changed without the admin key', async () => {
    const keys = await generateAdminKeys();
    const privateKey = await importPrivateKey(JSON.stringify(keys.privateJwk));
    const signed = await signRegistry(privateKey, [entry]);
    const added = { ...signed, households: [...signed.households, { ...entry, id: newHouseholdId(), label: 'Eindringling' }] };
    await expect(verifyRegistry(keys.publicJwk, JSON.stringify(added))).rejects.toBeInstanceOf(InvalidRegistryError);
  });

  it('rejects a registry signed with another key', async () => {
    const [admin, other] = await Promise.all([generateAdminKeys(), generateAdminKeys()]);
    const otherKey = await importPrivateKey(JSON.stringify(other.privateJwk));
    const text = serializeRegistry(await signRegistry(otherKey, [entry]));
    await expect(verifyRegistry(admin.publicJwk, text)).rejects.toBeInstanceOf(InvalidRegistryError);
    expect(await keysMatch(otherKey, admin.publicJwk)).toBe(false);
  });

  it('creates household ids and url-safe invite data', () => {
    expect(newHouseholdId()).toMatch(/^[a-f0-9]{16}$/);
    const text = JSON.stringify({ h: entry.id, t: 'github_pat_ÄÖ+/=' });
    expect(fromBase64Url(toBase64Url(text))).toBe(text);
    expect(toBase64Url(text)).toMatch(/^[A-Za-z0-9_-]+$/);
  });
});

describe('loadRegistry', () => {
  it('falls back to the last validly signed version when the newest is forged', async () => {
    const { memoryStore } = await import('../../src/storage/github');
    const { loadRegistry, REGISTRY_PATH } = await import('../../src/storage/registry');
    const keys = await generateAdminKeys();
    const privateKey = await importPrivateKey(JSON.stringify(keys.privateJwk));
    const store = memoryStore();
    const sha = await store.write(REGISTRY_PATH, serializeRegistry(await signRegistry(privateKey, [entry])), null, '');
    expect(await loadRegistry(store, keys.publicJwk)).toMatchObject({ households: [entry], tampered: false, sha });

    const forged = { ...(await signRegistry(privateKey, [entry])), households: [entry, { ...entry, id: newHouseholdId() }] };
    const forgedSha = await store.write(REGISTRY_PATH, JSON.stringify(forged), sha, '');
    expect(await loadRegistry(store, keys.publicJwk)).toMatchObject({ households: [entry], tampered: true, sha: forgedSha });
  });
});

describe('loadRegistry under many forged versions', () => {
  const forgeMany = async (count: number) => {
    const { memoryStore } = await import('../../src/storage/github');
    const { REGISTRY_PATH } = await import('../../src/storage/registry');
    const keys = await generateAdminKeys();
    const privateKey = await importPrivateKey(JSON.stringify(keys.privateJwk));
    const store = memoryStore();
    const valid = serializeRegistry(await signRegistry(privateKey, [entry]));
    let sha = await store.write(REGISTRY_PATH, valid, null, '');
    const forged = JSON.stringify({ ...(await signRegistry(privateKey, [entry])), households: [] });
    for (let i = 0; i < count; i++) sha = await store.write(REGISTRY_PATH, forged, sha, '');
    return { store, keys, valid };
  };

  it('looks further back than one page of history', async () => {
    const { loadRegistry } = await import('../../src/storage/registry');
    const { store, keys } = await forgeMany(150);
    expect(await loadRegistry(store, keys.publicJwk)).toMatchObject({ households: [entry], tampered: true });
  });

  it('falls back to the registry the device checked before', async () => {
    const { loadRegistry } = await import('../../src/storage/registry');
    const { store, keys, valid } = await forgeMany(520);
    await expect(loadRegistry(store, keys.publicJwk)).rejects.toBeInstanceOf(InvalidRegistryError);
    expect(await loadRegistry(store, keys.publicJwk, valid)).toMatchObject({ households: [entry], tampered: true, text: valid });
    await expect(loadRegistry(store, keys.publicJwk, '{"forged":true}')).rejects.toBeInstanceOf(InvalidRegistryError);
  });
});
