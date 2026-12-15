import type { OrganizationEntitlementsDto } from "./gen/types.gen.js";

export type OrbisModuleId = "core" | "autopilot" | "learning" | "live";

/**
 * Check whether a module is both compiled into the active server
 * and enabled for the current organization.
 */
export function isModuleEnabled(
  entitlements: OrganizationEntitlementsDto | null | undefined,
  moduleId: OrbisModuleId,
): boolean {
  if (moduleId === "core") {
    return true;
  }
  if (
    !entitlements ||
    !Array.isArray(entitlements.compiled_modules) ||
    !Array.isArray(entitlements.enabled_modules)
  ) {
    return false;
  }
  const isCompiled = entitlements.compiled_modules.some(
    (m) => m.id === moduleId,
  );
  if (!isCompiled) {
    return false;
  }
  return entitlements.enabled_modules.includes(moduleId);
}

/**
 * Return the list of active module IDs for UI navigation filtering.
 */
export function getEnabledModuleIds(
  entitlements: OrganizationEntitlementsDto | null | undefined,
): OrbisModuleId[] {
  if (
    !entitlements ||
    !Array.isArray(entitlements.compiled_modules) ||
    !Array.isArray(entitlements.enabled_modules)
  ) {
    return ["core"];
  }
  const compiledIds = new Set(entitlements.compiled_modules.map((m) => m.id));
  const active = entitlements.enabled_modules.filter(
    (id): id is OrbisModuleId => compiledIds.has(id),
  );
  if (!active.includes("core")) {
    active.unshift("core");
  }
  return active;
}
