import { createQuery, useQueryClient } from "@tanstack/svelte-query";
import {
  api,
  queryClient,
  queryKeys,
  type AccountDto,
  type CalendarDefaultsDto,
  type DiscountTemplateDto,
  type DocumentRequirementDto,
  type FeeTemplateDto,
  type OnboardingStateDto,
  type OrganizationSettingsDto,
  type OrgDto,
  type RoomDto,
} from "$lib/api";
import type { EntityProfile } from "$lib/api/entity-profile.types";

const ONBOARDING_STALE_MS = 5 * 60 * 1000;

export function onboardingStateQueryOptions(orgId: string) {
  return {
    queryKey: queryKeys.onboarding.state(orgId),
    queryFn: () => api.onboardingGetState(orgId),
  };
}

export function createOnboardingStateQuery(
  orgId: () => string,
  enabled = true,
) {
  return createQuery(() => ({
    ...onboardingStateQueryOptions(orgId()),
    enabled: enabled && Boolean(orgId()),
  }));
}

export async function fetchLatestOnboardingState(
  orgId: string,
): Promise<OnboardingStateDto> {
  return queryClient.fetchQuery({
    ...onboardingStateQueryOptions(orgId),
    staleTime: 0,
  });
}

/** Country-profile & institution defaults from Backend (/api/v1/onboarding/defaults). */
export function createOnboardingDefaultsQuery(orgId: () => string) {
  return createQuery<CalendarDefaultsDto | null>(() => ({
    queryKey: ["onboarding", "defaults", orgId()],
    queryFn: () => api.getOnboardingDefaults(orgId()).catch(() => null),
    enabled: Boolean(orgId()),
    staleTime: 10 * 60 * 1000,
  }));
}

/** Entity Profile (single source of truth for institution type, grading, calendar). */
export function createOnboardingEntityProfileQuery(orgId: () => string) {
  return createQuery<EntityProfile | null>(() => ({
    queryKey: ["onboarding", "entity-profile", orgId()],
    queryFn: () =>
      api
        .getSettings()
        .then(
          (s) =>
            (s as { entity_profile?: EntityProfile | null }).entity_profile ??
            null,
        )
        .catch(() => null),
    enabled: Boolean(orgId()),
    staleTime: 10 * 60 * 1000,
  }));
}

/** Current organization details (currency, timezone, locale, metadata). */
export function createOnboardingOrgQuery(orgId: () => string) {
  return createQuery<OrgDto>(() => ({
    queryKey: queryKeys.org.current(),
    queryFn: () => api.getCurrentOrg(),
    enabled: Boolean(orgId()),
    staleTime: ONBOARDING_STALE_MS,
  }));
}

export function createOnboardingRoomsQuery(orgId: () => string) {
  return createQuery<RoomDto[]>(() => ({
    queryKey: ["onboarding", "rooms", orgId()],
    queryFn: () => api.listRooms(),
    enabled: Boolean(orgId()),
    staleTime: ONBOARDING_STALE_MS,
  }));
}

export function createOnboardingFinanceQueries(orgId: () => string) {
  const accountsQuery = createQuery<AccountDto[]>(() => ({
    queryKey: ["onboarding", "accounts", orgId()],
    queryFn: () => api.listAccounts(),
    enabled: Boolean(orgId()),
    staleTime: ONBOARDING_STALE_MS,
  }));

  const feeTemplatesQuery = createQuery<FeeTemplateDto[]>(() => ({
    queryKey: ["onboarding", "fee-templates", orgId()],
    queryFn: () => api.listFeeTemplates(),
    enabled: Boolean(orgId()),
    staleTime: ONBOARDING_STALE_MS,
  }));

  const discountTemplatesQuery = createQuery<DiscountTemplateDto[]>(() => ({
    queryKey: ["onboarding", "discount-templates", orgId()],
    queryFn: () => api.listDiscountTemplates(),
    enabled: Boolean(orgId()),
    staleTime: ONBOARDING_STALE_MS,
  }));

  return { accountsQuery, feeTemplatesQuery, discountTemplatesQuery };
}

export function createOnboardingOperationsQueries(orgId: () => string) {
  const settingsQuery = createQuery<OrganizationSettingsDto>(() => ({
    queryKey: ["onboarding", "settings", orgId()],
    queryFn: () => api.getSettings(),
    enabled: Boolean(orgId()),
    staleTime: ONBOARDING_STALE_MS,
  }));

  const documentsQuery = createQuery<DocumentRequirementDto[]>(() => ({
    queryKey: ["onboarding", "document-requirements", orgId()],
    queryFn: () => api.listDocumentRequirements(),
    enabled: Boolean(orgId()),
    staleTime: ONBOARDING_STALE_MS,
  }));

  return { settingsQuery, documentsQuery };
}

export function useOnboardingQueryClient() {
  return useQueryClient();
}
