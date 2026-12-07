export type PreferenceScope =
  | "device"
  | "user"
  | "user_org"
  | "user_org_screen";

export interface ScopeIds {
  userId?: string;
  orgId?: string;
  screenId?: string;
}

const PREFIX = "orbis:v2";

function sanitizeSegment(value: string, fallback: string): string {
  const trimmed = value.trim();
  return encodeURIComponent(trimmed || fallback);
}

/**
 * Build a deterministic, versioned v2 storage key for a given scope.
 * Returns `null` if a required scope identifier (`userId`, `orgId`, `screenId`) is missing.
 */
export function buildStorageKey(
  scope: PreferenceScope,
  domain: string,
  key: string,
  ids: ScopeIds = {},
): string | null {
  const safeDomain = sanitizeSegment(domain, "general");
  const safeKey = sanitizeSegment(key, "default");

  switch (scope) {
    case "device":
      return `${PREFIX}:device:${safeDomain}:${safeKey}`;
    case "user": {
      if (!ids.userId?.trim()) return null;
      return `${PREFIX}:user:${sanitizeSegment(ids.userId, "")}:${safeDomain}:${safeKey}`;
    }
    case "user_org": {
      if (!ids.userId?.trim() || !ids.orgId?.trim()) return null;
      return `${PREFIX}:org:${sanitizeSegment(ids.orgId, "")}:user:${sanitizeSegment(ids.userId, "")}:${safeDomain}:${safeKey}`;
    }
    case "user_org_screen": {
      if (!ids.userId?.trim() || !ids.orgId?.trim() || !ids.screenId?.trim()) {
        return null;
      }
      return `${PREFIX}:org:${sanitizeSegment(ids.orgId, "")}:user:${sanitizeSegment(ids.userId, "")}:screen:${sanitizeSegment(ids.screenId, "")}:${safeDomain}:${safeKey}`;
    }
  }
}

/**
 * Build a scoped prefix string for packages (`svelte-grid`, `table`, `FilterTemplateManager`)
 * without coupling those packages to `authStore` or `orgContext`.
 */
export function buildPackageStorageScope(ids: {
  userId?: string;
  orgId?: string;
}): string {
  if (ids.userId?.trim() && ids.orgId?.trim()) {
    return `org:${encodeURIComponent(ids.orgId.trim())}:user:${encodeURIComponent(ids.userId.trim())}`;
  }
  if (ids.userId?.trim()) {
    return `user:${encodeURIComponent(ids.userId.trim())}`;
  }
  if (ids.orgId?.trim()) {
    return `org:${encodeURIComponent(ids.orgId.trim())}`;
  }
  return "device";
}
