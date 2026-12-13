/** A sentence for the user, whatever went wrong. */
export const describeError = (error: unknown): string => {
  if (error instanceof Error) {
    switch (error.name) {
      case 'AccessError':
        return 'Kein Zugriff auf die Daten: Der Zugangsschlüssel (Token) ist ungültig oder abgelaufen. Bitte um einen neuen Einladungslink.';
      case 'RemoteError':
      case 'ConflictError':
      case 'DecryptionError':
      case 'InvalidRegistryError':
      case 'InvalidHouseholdFileError':
      case 'RollbackError':
      case 'MissingHouseholdError':
        return error.message;
      default:
        return `Unerwarteter Fehler: ${error.message}`;
    }
  }
  return String(error);
};
