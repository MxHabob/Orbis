<script lang="ts">
import { createMutation } from "@tanstack/svelte-query";
import { LoadingIndicator, toast } from "@orbis/ui";
import * as m from "$lib/paraglide/messages";
import { api, extractErrorMessage, queryKeys } from "$lib/api";
import { Button } from "@orbis/ui/button";
import { Input } from "@orbis/ui/input";
import { Label } from "@orbis/ui/label";
import { Checkbox } from "@orbis/ui/checkbox";
import {
  Select,
  SelectTrigger,
  SelectContent,
  SelectItem,
} from "@orbis/ui/select";
import CurrencySelector from "$lib/shared/components/currency-selector.svelte";
import TimezoneSettings from "$lib/shared/components/timezone-settings.svelte";
import OnboardingSection from "../onboarding-section.svelte";
import {
  createOnboardingDefaultsQuery,
  createOnboardingOrgQuery,
  useOnboardingQueryClient,
} from "../onboarding-queries";
import { refreshOnboardingState } from "../refresh-onboarding-state";
import { BilingualNameFields } from "@orbis/ui/bilingual-name-fields";
import { suggestLocalTranslation } from "$lib/shared/translation/local-engine";

let { orgId }: { orgId: string } = $props();

const queryClient = useOnboardingQueryClient();
const orgQuery = createOnboardingOrgQuery(() => orgId);
const defaultsQuery = createOnboardingDefaultsQuery(() => orgId);

const saveOrganizationMutation = createMutation(() => ({
  mutationFn: (request: {
    name: string;
    name_ar?: string;
    slug?: string;
    base_currency_code: string;
    timezone: string;
    locale: string;
    is_hijri_enabled: boolean;
    metadata: Record<string, unknown>;
  }) => api.updateCurrentOrg(request),
  onSuccess: async () => {
    await Promise.all([
      queryClient.invalidateQueries({ queryKey: queryKeys.org.current() }),
      queryClient.invalidateQueries({
        queryKey: queryKeys.onboarding.state(orgId),
      }),
    ]);
  },
}));

const isLoading = $derived(orgQuery.isLoading);
const profileError = $derived(
  orgQuery.isError ? extractErrorMessage(orgQuery.error) : null,
);
const isSaving = $derived(saveOrganizationMutation.isPending);

let hydratedOrgId = $state("");
let name = $state("");
let nameAr = $state("");
let slug = $state("");
let baseCurrencyCode = $state("");
let timezone = $state("");
let locale = $state("ar");
let isHijriEnabled = $state(false);
let countryName = $state("");
let ministryName = $state("");
let regionName = $state("");
let organizationMetadata = $state<Record<string, unknown>>({});

$effect(() => {
  const org = orgQuery.data;
  if (!org || org.id !== orgId || hydratedOrgId === org.id) return;
  hydratedOrgId = org.id;

  name = org.name || "";
  nameAr = org.name_ar || "";
  slug = org.slug || "";
  baseCurrencyCode = org.base_currency_code || "";
  timezone = org.timezone || "";
  locale = org.locale || "ar";
  isHijriEnabled = Boolean(org.is_hijri_enabled);

  const metadata =
    org.metadata &&
    typeof org.metadata === "object" &&
    !Array.isArray(org.metadata)
      ? (org.metadata as Record<string, unknown>)
      : {};
  organizationMetadata = metadata;
  countryName =
    typeof metadata.country_name === "string" ? metadata.country_name : "";
  ministryName =
    typeof metadata.ministry_name === "string" ? metadata.ministry_name : "";
  regionName =
    typeof metadata.region_name === "string" ? metadata.region_name : "";
});

// Auto-fill ministry/country from Country Profile if empty
$effect(() => {
  const authority = defaultsQuery.data?.authority;
  if (!authority) return;
  if (!ministryName.trim()) {
    ministryName = authority.ministry_name_ar || authority.ministry_name || "";
  }
});

async function saveOrganization() {
  if (isLoading || profileError || isSaving) return;
  if (!name.trim()) {
    toast.error(m.onboarding_step1_err_name());
    return;
  }

  const nextMetadata: Record<string, unknown> = {
    ...organizationMetadata,
    country_name: countryName.trim() || null,
    ministry_name: ministryName.trim() || null,
    region_name: regionName.trim() || null,
  };

  try {
    await saveOrganizationMutation.mutateAsync({
      name: name.trim(),
      name_ar: nameAr.trim() || undefined,
      slug: slug.trim() || undefined,
      base_currency_code: baseCurrencyCode,
      timezone,
      locale,
      is_hijri_enabled: isHijriEnabled,
      metadata: nextMetadata,
    });
    organizationMetadata = nextMetadata;
    await refreshOnboardingState(orgId, m.common_action_failed());
    toast.success(m.onboarding_step1_saved_success());
  } catch (err) {
    toast.error(extractErrorMessage(err));
  }
}
</script>

<div class="space-y-5">
  {#if isLoading}
    <div class="flex items-center justify-center gap-2 p-12 text-sm text-muted-foreground">
      <LoadingIndicator size={16} class="size-4 text-primary" />
      <span>{m.common_control_loading()}</span>
    </div>
  {:else if profileError}
    <div class="space-y-3 rounded-md border border-border p-4">
      <p class="text-sm text-destructive" role="alert">{profileError}</p>
      <Button variant="outline" size="sm" onclick={() => orgQuery.refetch()}>
        {m.onboarding_retry()}
      </Button>
    </div>
  {:else}
    <!-- Basic Identity & Official Metadata -->
    <OnboardingSection
      title={m.onboarding_step1_identity_title()}
      description={m.onboarding_step1_identity_desc()}
      isComplete={Boolean(name.trim())}
    >
      <div class="space-y-4">
        <BilingualNameFields
          arId="org-name-ar"
          enId="org-name"
          arLabel={m.onboarding_step1_name_ar()}
          enLabel={m.onboarding_step1_name_en()}
          bind:arValue={nameAr}
          bind:enValue={name}
          arPlaceholder={m.onboarding_step1_name_ar_placeholder()}
          enPlaceholder={m.onboarding_step1_name_en_placeholder()}
          kind="label"
          requestSuggestion={suggestLocalTranslation}
          replaceUneditedInitialValues
          enRequired
          disabled={isSaving}
          loadingMessage={m.bilingual_entry_loading()}
          failureMessage={m.bilingual_entry_failure()}
        />

        <div class="grid gap-3 sm:grid-cols-2">
          <div class="space-y-1.5">
            <Label for="org-slug" class="text-xs font-medium">
              {m.onboarding_step1_slug()}
            </Label>
            <Input
              id="org-slug"
              bind:value={slug}
              placeholder={m.onboarding_step1_slug_placeholder()}
              class="font-mono text-xs"
            />
          </div>
          <div class="space-y-1.5">
            <Label for="onboarding-ministry-name" class="text-xs font-medium">
              {m.onboarding_org_ministry_name()}
            </Label>
            <Input
              id="onboarding-ministry-name"
              bind:value={ministryName}
              disabled={isSaving}
            />
          </div>
          <div class="space-y-1.5">
            <Label for="onboarding-country-name" class="text-xs font-medium">
              {m.onboarding_org_country_name()}
            </Label>
            <Input
              id="onboarding-country-name"
              bind:value={countryName}
              disabled={isSaving}
            />
          </div>
          <div class="space-y-1.5">
            <Label for="onboarding-region-name" class="text-xs font-medium">
              {m.onboarding_org_region_name()}
            </Label>
            <Input
              id="onboarding-region-name"
              bind:value={regionName}
              disabled={isSaving}
            />
          </div>
        </div>
      </div>
    </OnboardingSection>

    <!-- Regional & Financial Preferences -->
    <OnboardingSection
      title={m.onboarding_step1_regional_title()}
      description={m.onboarding_step1_regional_desc()}
      isComplete={Boolean(baseCurrencyCode && timezone)}
    >
      <div class="grid gap-4 sm:grid-cols-2">
        <CurrencySelector
          bind:currentCurrency={baseCurrencyCode}
          compact={true}
          title={m.onboarding_step1_currency()}
        />

        <TimezoneSettings
          bind:currentTimezone={timezone}
          compact={true}
          title={m.onboarding_step1_timezone()}
        />

        <div class="space-y-1.5">
          <Label class="text-xs font-medium">
            {m.onboarding_step1_locale()}
          </Label>
          <Select
            type="single"
            value={locale.startsWith("ar") ? "ar" : "en"}
            onValueChange={(value) => { if (value) locale = value; }}
          >
            <SelectTrigger class="w-full">
              {locale.startsWith("ar")
                ? m.onboarding_step1_locale_ar()
                : m.onboarding_step1_locale_en()}
            </SelectTrigger>
            <SelectContent>
              <SelectItem value="ar">{m.onboarding_step1_locale_ar()}</SelectItem>
              <SelectItem value="en">{m.onboarding_step1_locale_en()}</SelectItem>
            </SelectContent>
          </Select>
        </div>

        <Label
          for="hijri-toggle"
          class="flex cursor-pointer items-center gap-3 self-end rounded-md border border-border/50 px-3 py-2 font-normal"
        >
          <Checkbox id="hijri-toggle" bind:checked={isHijriEnabled} />
          <div class="space-y-0.5">
            <span class="block text-xs font-medium text-foreground">
              {m.onboarding_step1_hijri_toggle()}
            </span>
            <span class="block text-[11px] text-muted-foreground">
              {m.onboarding_step1_hijri_desc()}
            </span>
          </div>
        </Label>
      </div>
    </OnboardingSection>

    <div class="flex items-center justify-end pt-2">
      <Button
        variant="lime"
        size="sm"
        disabled={isSaving}
        onclick={saveOrganization}
        class="h-8 px-4 text-xs font-semibold"
      >
        {isSaving ? m.onboarding_saving_btn() : m.onboarding_save_btn()}
      </Button>
    </div>
  {/if}
</div>
