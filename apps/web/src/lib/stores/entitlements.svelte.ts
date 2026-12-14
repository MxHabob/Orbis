import { api, extractErrorMessage } from "$lib/api";
import {
  getEnabledModuleIds,
  isModuleEnabled,
  type OrbisModuleId,
  type OrganizationEntitlementsDto,
} from "@orbis/sdk";

class EntitlementsStore {
  entitlements = $state<OrganizationEntitlementsDto | null>(null);
  isLoading = $state(false);
  hasLoaded = $state(false);
  error = $state<string | null>(null);

  enabledModules = $derived<OrbisModuleId[]>(
    getEnabledModuleIds(this.entitlements),
  );

  isEnabled(moduleId: OrbisModuleId): boolean {
    return isModuleEnabled(this.entitlements, moduleId);
  }

  async load(): Promise<void> {
    if (this.isLoading) return;
    this.isLoading = true;
    this.error = null;
    try {
      this.entitlements = await api.getMyEntitlements();
      this.hasLoaded = true;
    } catch (err) {
      this.error = extractErrorMessage(err);
    } finally {
      this.isLoading = false;
    }
  }

  async setModuleEnabled(
    moduleId: OrbisModuleId,
    enabled: boolean,
  ): Promise<void> {
    this.error = null;
    try {
      this.entitlements = await api.updateMyEntitlement(moduleId, enabled);
      this.hasLoaded = true;
    } catch (err) {
      this.error = extractErrorMessage(err);
      throw err;
    }
  }

  reset(): void {
    this.entitlements = null;
    this.hasLoaded = false;
    this.error = null;
  }
}

export const entitlementsStore = new EntitlementsStore();
