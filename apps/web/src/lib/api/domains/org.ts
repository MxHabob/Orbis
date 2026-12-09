import type { ApiTransport } from "../transport";
import {
  getCurrentOrg as sdk_getCurrentOrg,
  updateCurrentOrg as sdk_updateCurrentOrg,
  getSettings as sdk_getSettings,
  updateSettings as sdk_updateSettings,
  createOrgUnit as sdk_createOrgUnit,
  updateOrgUnit as sdk_updateOrgUnit,
  listOrgUnits as sdk_listOrgUnits,
  getOrgUnit as sdk_getOrgUnit,
  deleteOrgUnit as sdk_deleteOrgUnit,
  connectApp as sdk_connectApp,
  listIntegrations as sdk_listIntegrations,
  getIntegrationStatus as sdk_getIntegrationStatus,
  disconnectApp as sdk_disconnectApp,
  toggleIntegration as sdk_toggleIntegration,
} from "@orbis/sdk";
import type {
  OrgDto,
  UpdateOrgRequest,
  OrgUnitDto,
  CreateOrgUnitRequest,
  UpdateOrgUnitRequest,
  OrganizationSettingsDto,
  DashboardCountsDto,
  DashboardAccessDto,
  IntegrationDto,
  IntegrationStatusResponse,
  MulverseConnectionDto,
  MulverseDeploymentDto,
  MulverseEndpointDto,
  MulverseDeploymentRequest,
  MulverseEndpointRequest,
  MulverseEndpointUpdateRequest,
  ConnectAppRequest,
} from "../types";

export function createOrgApi(transport: ApiTransport) {
  const api = {
    // ── Organization ────────────────────────────────────────────
    async getCurrentOrg(): Promise<OrgDto> {
      return transport.call(sdk_getCurrentOrg({ client: transport.client }));
    },

    async updateCurrentOrg(req: UpdateOrgRequest): Promise<OrgDto> {
      return transport.call(
        sdk_updateCurrentOrg({ client: transport.client, body: req }),
      );
    },

    async getSettings(): Promise<OrganizationSettingsDto> {
      return transport.call(
        sdk_getSettings({ client: transport.client }),
      ) as Promise<OrganizationSettingsDto>;
    },

    async updateSettings(
      settings: OrganizationSettingsDto,
    ): Promise<OrganizationSettingsDto> {
      return transport.call(
        sdk_updateSettings({ client: transport.client, body: settings }),
      ) as Promise<OrganizationSettingsDto>;
    },

    async getDashboard(
      orgUnitId?: string,
      periodId?: string,
    ): Promise<DashboardCountsDto> {
      const path = "/api/v1/organizations/current/dashboard";
      const params = new URLSearchParams();
      if (orgUnitId) params.set("org_unit_id", orgUnitId);
      if (periodId) params.set("period_id", periodId);
      const qs = params.toString();
      return transport.fetchApi(qs ? `${path}?${qs}` : path);
    },

    async getDashboardAccess(): Promise<DashboardAccessDto> {
      return transport.fetchApi(
        "/api/v1/organizations/current/dashboard/access",
      );
    },

    // ── OrgUnits ────────────────────────────────────────────────
    async createOrgUnit(req: CreateOrgUnitRequest): Promise<OrgUnitDto> {
      return transport.call(
        sdk_createOrgUnit({ client: transport.client, body: req }),
      );
    },

    async updateOrgUnit(
      id: string,
      req: UpdateOrgUnitRequest,
    ): Promise<OrgUnitDto> {
      return transport.call(
        sdk_updateOrgUnit({
          client: transport.client,
          path: { id },
          body: req,
        }),
      );
    },

    async listOrgUnits(): Promise<OrgUnitDto[]> {
      return (
        transport.call(sdk_listOrgUnits({ client: transport.client })) ?? []
      );
    },

    async getOrgUnit(id: string): Promise<OrgUnitDto> {
      return transport.call(
        sdk_getOrgUnit({ client: transport.client, path: { id } }),
      );
    },

    async deleteOrgUnit(id: string): Promise<void> {
      await transport.call(
        sdk_deleteOrgUnit({ client: transport.client, path: { id } }),
      );
    },

    // ── Integration ─────────────────────────────────────────────
    async connectApp(req: ConnectAppRequest): Promise<IntegrationDto> {
      return transport.call(
        sdk_connectApp({ client: transport.client, body: req }),
      );
    },

    async listIntegrations(): Promise<IntegrationDto[]> {
      return (
        (await transport.call(
          sdk_listIntegrations({ client: transport.client }),
        )) ?? []
      );
    },

    async discoverIntegrationCapabilities(category?: string) {
      const response = await transport.call(
        transport.client.get({
          url: "/api/v1/integrations/capabilities",
          query: category ? { category } : undefined,
        }),
      );
      return Array.isArray(response) ? response : [];
    },

    async listIntegrationManifests(category?: string) {
      const response = await transport.call(
        transport.client.get({
          url: "/api/v1/integrations/manifests",
          query: category ? { category } : undefined,
        }),
      );
      return Array.isArray(response) ? response : [];
    },

    async getIntegrationStatus(
      providerName: string,
    ): Promise<IntegrationStatusResponse> {
      return transport.call(
        sdk_getIntegrationStatus({
          client: transport.client,
          path: { provider_name: providerName },
        }),
      );
    },

    async disconnectApp(providerName: string): Promise<boolean> {
      return transport.call(
        sdk_disconnectApp({
          client: transport.client,
          path: { provider_name: providerName },
        }),
      );
    },

    async toggleIntegration(
      providerName: string,
      isEnabled: boolean,
    ): Promise<boolean> {
      return transport.call(
        sdk_toggleIntegration({
          client: transport.client,
          path: { provider_name: providerName },
          body: { is_enabled: isEnabled },
        }),
      );
    },

    // ── Mulverse organization deployment management ────────────
    async getMulverseConnection(): Promise<MulverseConnectionDto> {
      return transport.fetchApi("/api/v1/orbis-mobile");
    },

    async connectMulverse(apiKey: string): Promise<MulverseConnectionDto> {
      return transport.fetchApi("/api/v1/orbis-mobile", {
        method: "PUT",
        body: JSON.stringify({ api_key: apiKey }),
      });
    },

    async disconnectMulverse(): Promise<boolean> {
      return transport.fetchApi("/api/v1/orbis-mobile", { method: "DELETE" });
    },

    async listMulverseDeployments(): Promise<MulverseDeploymentDto[]> {
      return transport.fetchApi("/api/v1/orbis-mobile/deployments");
    },

    async createMulverseDeployment(
      req: MulverseDeploymentRequest,
    ): Promise<MulverseDeploymentDto> {
      return transport.fetchApi("/api/v1/orbis-mobile/deployments", {
        method: "POST",
        body: JSON.stringify(req),
      });
    },

    async updateMulverseDeployment(
      id: string,
      req: Partial<MulverseDeploymentRequest>,
    ): Promise<MulverseDeploymentDto> {
      return transport.fetchApi(
        `/api/v1/orbis-mobile/deployments/${encodeURIComponent(id)}`,
        {
          method: "PUT",
          body: JSON.stringify(req),
        },
      );
    },

    async listMulverseEndpoints(
      deploymentId: string,
    ): Promise<MulverseEndpointDto[]> {
      return transport.fetchApi(
        `/api/v1/orbis-mobile/deployments/${encodeURIComponent(deploymentId)}/endpoints`,
      );
    },

    async createMulverseEndpoint(
      deploymentId: string,
      req: MulverseEndpointRequest,
    ): Promise<MulverseEndpointDto> {
      return transport.fetchApi(
        `/api/v1/orbis-mobile/deployments/${encodeURIComponent(deploymentId)}/endpoints`,
        { method: "POST", body: JSON.stringify(req) },
      );
    },

    async updateMulverseEndpoint(
      id: string,
      req: MulverseEndpointUpdateRequest,
    ): Promise<MulverseEndpointDto> {
      return transport.fetchApi(
        `/api/v1/orbis-mobile/endpoints/${encodeURIComponent(id)}`,
        {
          method: "PUT",
          body: JSON.stringify(req),
        },
      );
    },
  };
  return api;
}
