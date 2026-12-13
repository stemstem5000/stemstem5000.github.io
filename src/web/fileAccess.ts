/**
 * Reading and writing meal plan files in the browser. Nothing is ever uploaded:
 * files are read locally and written back to the user's device.
 *
 * - Chromium (Chrome, Edge): the opened file is overwritten in place.
 * - Other browsers: saving hands out a new file, via the share sheet on touch
 *   devices (phones, tablets) and as a download elsewhere.
 */

const JSON_TYPES: FilePickerAcceptType[] = [{ description: 'Mahlzeitenplan', accept: { 'application/json': ['.json'] } }];

/** Where a document is saved to. */
export interface FileTarget {
  fileName: string;
  /** True if the target overwrites the same file (and can be read back for conflict checks). */
  overwritesInPlace: boolean;
  read?(): Promise<string>;
  write(content: string): Promise<void>;
}

export interface OpenedFile {
  fileName: string;
  content: string;
  target?: FileTarget;
}

export const canOverwriteFiles = (): boolean => typeof window.showOpenFilePicker === 'function';

/** True if the user cancelled a picker or the share sheet. */
export const isAbortError = (error: unknown): boolean => error instanceof DOMException && error.name === 'AbortError';

const handleTarget = (handle: FileSystemFileHandle): FileTarget => ({
  fileName: handle.name,
  overwritesInPlace: true,
  read: async () => (await handle.getFile()).text(),
  write: async (content) => {
    const writable = await handle.createWritable();
    await writable.write(content);
    await writable.close();
  },
});

const isTouchDevice = (): boolean => window.matchMedia('(pointer: coarse)').matches;

const download = (fileName: string, content: string): void => {
  const url = URL.createObjectURL(new Blob([content], { type: 'application/json' }));
  const link = Object.assign(document.createElement('a'), { href: url, download: fileName });
  link.click();
  setTimeout(() => URL.revokeObjectURL(url), 1000);
};

/** Hands the file to the user: share sheet on phones, download otherwise. */
export const deliverFile = async (fileName: string, content: string): Promise<void> => {
  const file = new File([content], fileName, { type: 'application/json' });
  if (isTouchDevice() && navigator.canShare?.({ files: [file] })) {
    await navigator.share({ files: [file] });
    return;
  }
  download(fileName, content);
};

const deliveryTarget = (fileName: string): FileTarget => ({
  fileName,
  overwritesInPlace: false,
  write: (content) => deliverFile(fileName, content),
});

/** Opens a file with the system picker (Chromium only); undefined if cancelled. */
export const pickFileToOpen = async (): Promise<OpenedFile | undefined> => {
  try {
    const [handle] = await window.showOpenFilePicker!({ types: JSON_TYPES, excludeAcceptAllOption: false });
    if (!handle) return undefined;
    await handle.requestPermission?.({ mode: 'readwrite' });
    return { fileName: handle.name, content: await (await handle.getFile()).text(), target: handleTarget(handle) };
  } catch (error) {
    if (isAbortError(error)) return undefined;
    throw error;
  }
};

/** Reads a file chosen via <input type="file"> (all browsers). */
export const readChosenFile = async (file: File): Promise<OpenedFile> => ({
  fileName: file.name,
  content: await file.text(),
});

/**
 * Decides where a document without target is saved: a file picked by the user
 * (Chromium) or delivery via share sheet / download. Undefined if cancelled.
 */
export const chooseSaveTarget = async (suggestedName: string): Promise<FileTarget | undefined> => {
  if (typeof window.showSaveFilePicker !== 'function') return deliveryTarget(suggestedName);
  try {
    return handleTarget(await window.showSaveFilePicker({ types: JSON_TYPES, suggestedName }));
  } catch (error) {
    if (isAbortError(error)) return undefined;
    throw error;
  }
};

