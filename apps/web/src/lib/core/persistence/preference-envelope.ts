export interface PreferenceEnvelope<T> {
  v: number;
  rev: number;
  updatedAt: number;
  data: T;
}

export function createEnvelope<T>(
  data: T,
  schemaVersion: number,
  prevRev = 0,
  now = Date.now(),
): PreferenceEnvelope<T> {
  return {
    v: schemaVersion,
    rev: Math.max(1, prevRev + 1),
    updatedAt: now,
    data,
  };
}

export function isNewerEnvelope<T>(
  incoming: PreferenceEnvelope<T>,
  current: PreferenceEnvelope<T> | null | undefined,
): boolean {
  if (!current) return true;
  if (incoming.rev !== current.rev) {
    return incoming.rev > current.rev;
  }
  return incoming.updatedAt >= current.updatedAt;
}

export function parseEnvelope<T>(
  raw: string | null,
  validate: (value: unknown) => value is T,
  migrate?: (fromVersion: number, rawData: unknown) => T,
  targetVersion = 1,
): PreferenceEnvelope<T> | null {
  if (!raw) return null;
  try {
    const parsed: unknown = JSON.parse(raw);
    if (
      parsed &&
      typeof parsed === "object" &&
      "v" in parsed &&
      "rev" in parsed &&
      "updatedAt" in parsed &&
      "data" in parsed
    ) {
      const env = parsed as Record<string, unknown>;
      const v = typeof env.v === "number" ? env.v : 1;
      const rev = typeof env.rev === "number" && env.rev >= 1 ? env.rev : 1;
      const updatedAt =
        typeof env.updatedAt === "number" ? env.updatedAt : Date.now();
      let data = env.data;
      if (v < targetVersion && migrate) {
        data = migrate(v, data);
      }
      if (!validate(data)) return null;
      return {
        v: targetVersion,
        rev,
        updatedAt,
        data,
      };
    }

    // Bare legacy JSON value without envelope
    const migrated = migrate ? migrate(0, parsed) : parsed;
    if (!validate(migrated)) return null;
    return {
      v: targetVersion,
      rev: 1,
      updatedAt: Date.now(),
      data: migrated,
    };
  } catch {
    return null;
  }
}
