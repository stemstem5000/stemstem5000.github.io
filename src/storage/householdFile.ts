import { z } from 'zod';
import { validateMealPlan, type MealPlan, type ValidationIssue } from '../domain';
import { decryptText, encryptText, type KdfParams } from './crypto';

/**
 * One household's file in the data repository. Only the key derivation
 * parameters are readable; the plan itself is encrypted.
 */

export const HOUSEHOLD_FORMAT = 'meal-plan-household';
export const HOUSEHOLD_FORMAT_VERSION = 1;

export interface HouseholdFile {
  format: typeof HOUSEHOLD_FORMAT;
  formatVersion: typeof HOUSEHOLD_FORMAT_VERSION;
  householdId: string;
  kdf: KdfParams;
  cipher: { name: 'AES-GCM'; iv: string };
  data: string;
}

/** What is encrypted. */
export interface HouseholdContent {
  plan: MealPlan;
  savedAt: string;
  /**
   * Counts up with every save. It is encrypted with the plan, so nobody
   * without the passphrase can forge it: a device that has seen revision n
   * rejects any file with a lower one, e.g. an old version written back by
   * someone with access to the repository. Files from before it was added count as 0.
   */
  revision: number;
}

export const HOUSEHOLD_ID = /^[a-f0-9]{16}$/;

export const householdPath = (householdId: string): string => `households/${householdId}.json`;

const base64 = z.string().regex(/^[A-Za-z0-9+/]*={0,2}$/);

const fileSchema = z.object({
  format: z.literal(HOUSEHOLD_FORMAT),
  formatVersion: z.literal(HOUSEHOLD_FORMAT_VERSION),
  householdId: z.string().regex(HOUSEHOLD_ID),
  kdf: z.object({
    name: z.literal('PBKDF2'),
    hash: z.literal('SHA-256'),
    iterations: z.number().int().min(1000).max(10_000_000),
    salt: base64,
  }),
  cipher: z.object({ name: z.literal('AES-GCM'), iv: base64 }),
  data: base64,
});

export class InvalidHouseholdFileError extends Error {
  constructor(readonly issues: ValidationIssue[]) {
    super(`Ungültige Haushaltsdatei: ${issues.map((i) => `${i.path || '(Datei)'}: ${i.message}`).join('; ')}`);
    this.name = 'InvalidHouseholdFileError';
  }
}

export const parseHouseholdFile = (text: string, expectedId: string): HouseholdFile => {
  let raw: unknown;
  try {
    raw = JSON.parse(text);
  } catch {
    throw new InvalidHouseholdFileError([{ path: '', message: 'Kein gültiges JSON' }]);
  }
  const result = fileSchema.safeParse(raw);
  if (!result.success) {
    throw new InvalidHouseholdFileError(result.error.issues.map((i) => ({ path: i.path.join('.'), message: i.message })));
  }
  if (result.data.householdId !== expectedId) {
    throw new InvalidHouseholdFileError([{ path: 'householdId', message: 'Gehört zu einem anderen Haushalt' }]);
  }
  return result.data;
};

export const serializeHouseholdFile = (file: HouseholdFile): string => `${JSON.stringify(file, null, 2)}\n`;

/** The ciphertext is bound to the household, so a file copied to another household cannot be opened there. */
const context = (householdId: string) => `${HOUSEHOLD_FORMAT}:v${HOUSEHOLD_FORMAT_VERSION}:${householdId}`;

export const encryptHousehold = async (
  key: CryptoKey,
  kdf: KdfParams,
  householdId: string,
  content: HouseholdContent,
): Promise<HouseholdFile> => {
  const encrypted = await encryptText(key, JSON.stringify(content), context(householdId));
  return {
    format: HOUSEHOLD_FORMAT,
    formatVersion: HOUSEHOLD_FORMAT_VERSION,
    householdId,
    kdf,
    cipher: { name: 'AES-GCM', iv: encrypted.iv },
    data: encrypted.data,
  };
};

/** Decrypts and validates; throws DecryptionError for a wrong key and InvalidHouseholdFileError for bad content. */
export const decryptHousehold = async (key: CryptoKey, file: HouseholdFile): Promise<HouseholdContent> => {
  const text = await decryptText(key, { iv: file.cipher.iv, data: file.data }, context(file.householdId));
  const raw = JSON.parse(text) as { plan?: unknown; savedAt?: unknown; revision?: unknown };
  const plan = validateMealPlan(raw.plan);
  if (!plan.ok) throw new InvalidHouseholdFileError(plan.issues);
  const revision = typeof raw.revision === 'number' && Number.isSafeInteger(raw.revision) && raw.revision >= 0 ? raw.revision : 0;
  return { plan: plan.plan, savedAt: typeof raw.savedAt === 'string' ? raw.savedAt : '', revision };
};
