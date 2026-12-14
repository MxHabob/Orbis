import { useQuery } from "@tanstack/react-query";
import {
  getEnabledModuleIds,
  isModuleEnabled,
  type OrbisModuleId,
  type OrganizationEntitlementsDto,
} from "@orbis/sdk";
import { useAuth } from "@/lib/api";
import { api } from "@/lib/api/client";

export const entitlementsQueryKey = ["me", "entitlements"] as const;

export function useEntitlements() {
  const { isAuthenticated, user } = useAuth();
  const orgId = user?.org_id ?? null;

  const query = useQuery<OrganizationEntitlementsDto | null>({
    queryKey: [...entitlementsQueryKey, orgId],
    enabled: isAuthenticated && Boolean(orgId),
    staleTime: 5 * 60 * 1000,
    queryFn: async () => {
      const response = await api.getMyEntitlements({ throwOnError: true });
      return response.data ?? null;
    },
  });

  const entitlements = query.data ?? null;

  return {
    ...query,
    entitlements,
    enabledModules: getEnabledModuleIds(entitlements),
    isModuleEnabled: (moduleId: OrbisModuleId) =>
      isModuleEnabled(entitlements, moduleId),
  };
}
