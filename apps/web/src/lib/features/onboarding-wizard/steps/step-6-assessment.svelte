<script lang="ts">
import * as m from "$lib/paraglide/messages";
import AcademicPolicyManager from "$lib/features/settings/academic-policy-manager.svelte";
import AssessmentSchemesManager from "$lib/features/settings/assessment-schemes-manager.svelte";
import { refreshOnboardingState } from "../refresh-onboarding-state";
import { Badge } from "@orbis/ui/badge";
import { Button } from "@orbis/ui/button";
import { createOnboardingDefaultsQuery } from "../onboarding-queries";
import { getLocale } from "$lib/paraglide/runtime";

let { orgId }: { orgId: string } = $props();

let activeTab = $state<"calculation" | "schemes">("calculation");

const defaultsQuery = createOnboardingDefaultsQuery(() => orgId);

const isArabic = $derived(getLocale() === "ar");
const schemes = $derived(defaultsQuery.data?.assessment_schemes ?? []);
const authority = $derived(defaultsQuery.data?.authority ?? null);

async function refreshTasks() {
  await refreshOnboardingState(orgId, m.common_action_failed());
}
</script>

<div class="flex flex-col gap-5">
  {#if schemes.length > 0 || authority}
    <div class="rounded-md border border-border/60 bg-card p-4 space-y-3">
      <div class="flex flex-wrap items-center justify-between gap-2">
        <h3 class="text-sm font-semibold text-foreground">
          {isArabic && authority?.ministry_name_ar
            ? authority.ministry_name_ar
            : authority?.ministry_name || m.onboarding_step6_label()}
        </h3>
        {#if authority?.institution_type}
          <Badge variant="outline" class="text-[11px] font-mono">
            {authority.institution_type}
          </Badge>
        {/if}
      </div>

      {#if schemes.length > 0}
        <div class="grid gap-2.5 sm:grid-cols-2 lg:grid-cols-4">
          {#each schemes as scheme}
            <div class="rounded-md border border-border/50 bg-background/60 p-3 space-y-1">
              <div class="flex items-center justify-between gap-2">
                <span class="text-xs font-semibold truncate">
                  {isArabic ? scheme.name_ar : scheme.name}
                </span>
                <Badge variant="outline" class="text-[10px] font-mono shrink-0">
                  {scheme.max_score}
                </Badge>
              </div>
              {#if scheme.description_ar}
                <p class="text-[11px] text-muted-foreground line-clamp-2">
                  {scheme.description_ar}
                </p>
              {:else}
                <p class="text-[11px] text-muted-foreground">
                  {scheme.scheme_type} · {scheme.passing_score}/{scheme.max_score}
                </p>
              {/if}
            </div>
          {/each}
        </div>
      {/if}
    </div>
  {/if}

  <!-- Tab Switcher -->
  <div class="flex flex-wrap items-center gap-2 border-b border-border/50 pb-3">
    <Button
      type="button"
      size="sm"
      variant={activeTab === "calculation" ? "default" : "ghost"}
      onclick={() => (activeTab = "calculation")}
    >
      {m.onboarding_step6_calculation_tab()}
    </Button>
    <Button
      type="button"
      size="sm"
      variant={activeTab === "schemes" ? "default" : "ghost"}
      onclick={() => (activeTab = "schemes")}
    >
      {m.onboarding_step6_assessment_schemes_tab()}
    </Button>
  </div>

  {#if activeTab === "calculation"}
    <div class="rounded-md border border-border/60 bg-card p-4">
      <AcademicPolicyManager {orgId} onSaved={refreshTasks} />
    </div>
  {:else}
    <div class="rounded-md border border-border/60 bg-card p-4">
      <AssessmentSchemesManager {orgId} />
    </div>
  {/if}
</div>
