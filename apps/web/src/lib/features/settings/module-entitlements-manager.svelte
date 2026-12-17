<!-- @component System modules showcase mosaic (top) and activation controls (bottom). -->
<script lang="ts">
import { onMount } from "svelte";
import * as m from "$lib/paraglide/messages";
import { Skeleton } from "@orbis/ui/skeleton";
import { toast } from "@orbis/ui";
import { entitlementsStore, licenseStore } from "$lib/stores";
import type { OrbisModuleId } from "@orbis/sdk";
import MosaicGrid from "./components/mosaic-grid.svelte";
import MosaicShowcaseTile, {
  type MosaicTone,
} from "./components/mosaic-showcase-tile.svelte";
import ModuleControlRow from "./components/module-control-row.svelte";

type ShowcaseCell =
  | {
      kind: "content";
      moduleId: OrbisModuleId;
      moduleLabel: string;
      tone: MosaicTone;
      title: () => string;
      subtitle: () => string;
    }
  | {
      kind: "spacer";
      tone?: MosaicTone;
    };

const SHOWCASE_LAYOUT: ShowcaseCell[] = [
  // Row 1
  {
    kind: "content",
    moduleId: "core",
    moduleLabel: "Core",
    tone: "primary",
    title: m.settings_modules_cap_core_records_title,
    subtitle: m.settings_modules_cap_core_records_desc,
  },
  { kind: "spacer", tone: "info" },
  { kind: "spacer", tone: "primary" },
  {
    kind: "content",
    moduleId: "learning",
    moduleLabel: "Learning",
    tone: "info",
    title: m.settings_modules_cap_learning_courses_title,
    subtitle: m.settings_modules_cap_learning_courses_desc,
  },
  {
    kind: "content",
    moduleId: "live",
    moduleLabel: "Live",
    tone: "success",
    title: m.settings_modules_cap_live_rooms_title,
    subtitle: m.settings_modules_cap_live_rooms_desc,
  },
  { kind: "spacer", tone: "success" },
  // Row 2
  { kind: "spacer", tone: "warning" },
  { kind: "spacer", tone: "info" },
  {
    kind: "content",
    moduleId: "core",
    moduleLabel: "Core",
    tone: "primary",
    title: m.settings_modules_cap_core_finance_title,
    subtitle: m.settings_modules_cap_core_finance_desc,
  },
  {
    kind: "content",
    moduleId: "autopilot",
    moduleLabel: "Autopilot",
    tone: "warning",
    title: m.settings_modules_cap_auto_schedule_title,
    subtitle: m.settings_modules_cap_auto_schedule_desc,
  },
  { kind: "spacer", tone: "success" },
  { kind: "spacer", tone: "primary" },
  // Row 3
  { kind: "spacer", tone: "info" },
  {
    kind: "content",
    moduleId: "learning",
    moduleLabel: "Learning",
    tone: "info",
    title: m.settings_modules_cap_learning_assess_title,
    subtitle: m.settings_modules_cap_learning_assess_desc,
  },
  {
    kind: "content",
    moduleId: "live",
    moduleLabel: "Live",
    tone: "success",
    title: m.settings_modules_cap_live_attendance_title,
    subtitle: m.settings_modules_cap_live_attendance_desc,
  },
  { kind: "spacer", tone: "primary" },
  { kind: "spacer", tone: "warning" },
  {
    kind: "content",
    moduleId: "autopilot",
    moduleLabel: "Autopilot",
    tone: "warning",
    title: m.settings_modules_cap_auto_alerts_title,
    subtitle: m.settings_modules_cap_auto_alerts_desc,
  },
  // Row 4
  {
    kind: "content",
    moduleId: "core",
    moduleLabel: "Core",
    tone: "primary",
    title: m.settings_modules_cap_core_hr_title,
    subtitle: m.settings_modules_cap_core_hr_desc,
  },
  {
    kind: "content",
    moduleId: "learning",
    moduleLabel: "Learning",
    tone: "info",
    title: m.settings_modules_cap_learning_progress_title,
    subtitle: m.settings_modules_cap_learning_progress_desc,
  },
  { kind: "spacer", tone: "success" },
  { kind: "spacer", tone: "info" },
  {
    kind: "content",
    moduleId: "live",
    moduleLabel: "Live",
    tone: "success",
    title: m.settings_modules_cap_live_recordings_title,
    subtitle: m.settings_modules_cap_live_recordings_desc,
  },
  {
    kind: "content",
    moduleId: "autopilot",
    moduleLabel: "Autopilot",
    tone: "warning",
    title: m.settings_modules_cap_auto_reports_title,
    subtitle: m.settings_modules_cap_auto_reports_desc,
  },
];

const MODULE_DESCRIPTIONS: Record<string, () => string> = {
  core: m.settings_modules_desc_core,
  learning: m.settings_modules_desc_learning,
  live: m.settings_modules_desc_live,
  autopilot: m.settings_modules_desc_autopilot,
};

let togglingModule = $state<string | null>(null);

const compiledModules = $derived(
  entitlementsStore.entitlements?.compiled_modules ?? [],
);

function getModuleDescription(moduleId: string): string {
  const resolver = MODULE_DESCRIPTIONS[moduleId];
  return resolver ? resolver() : m.settings_modules_desc_default();
}

onMount(() => {
  if (!entitlementsStore.hasLoaded) {
    void entitlementsStore.load();
  }
});

async function handleToggle(moduleId: string, nextEnabled: boolean) {
  togglingModule = moduleId;
  try {
    await entitlementsStore.setModuleEnabled(
      moduleId as OrbisModuleId,
      nextEnabled,
    );
  } catch (err) {
    toast.error(
      err instanceof Error ? err.message : m.learning_error_generic(),
    );
  } finally {
    togglingModule = null;
  }
}
</script>

<div class="space-y-8">
  <MosaicGrid columns={6}>
    {#each SHOWCASE_LAYOUT as cell, idx (idx)}
      {#if cell.kind === "spacer"}
        <MosaicShowcaseTile kind="spacer" tone={cell.tone} />
      {:else}
        {@const active = entitlementsStore.isEnabled(cell.moduleId)}
        <MosaicShowcaseTile
          kind="content"
          tone={cell.tone}
          moduleLabel={cell.moduleLabel}
          title={cell.title()}
          subtitle={cell.subtitle()}
          statusLabel={active
            ? m.settings_modules_status_active()
            : m.settings_modules_status_inactive()}
          {active}
        />
      {/if}
    {/each}
  </MosaicGrid>

  <section class="space-y-3">
    <div class="space-y-1">
      <h2 class="text-base font-semibold text-foreground">
        {m.settings_modules_control_title()}
      </h2>
      <p class="text-sm text-muted-foreground">
        {m.settings_modules_control_subtitle()}
      </p>
    </div>

    {#if entitlementsStore.isLoading && !entitlementsStore.hasLoaded}
      <div class="divide-y divide-border overflow-hidden rounded-md border border-border bg-card">
        {#each Array.from({ length: 4 }) as _, idx (idx)}
          <div class="flex items-center justify-between gap-4 px-5 py-4">
            <div class="space-y-2">
              <Skeleton class="h-4 w-36" />
              <Skeleton class="h-3.5 w-72" />
            </div>
            <Skeleton class="h-5 w-9 rounded-full" />
          </div>
        {/each}
      </div>
    {:else if compiledModules.length === 0}
      <div class="rounded-md border border-border bg-card p-5 text-sm text-muted-foreground">
        {m.learning_no_modules()}
      </div>
    {:else}
      <div class="divide-y divide-border overflow-hidden rounded-md border border-border bg-card">
        {#each compiledModules as mod (mod.id)}
          {@const enabled = entitlementsStore.isEnabled(mod.id as OrbisModuleId)}
          {@const licensed =
            mod.mandatory || licenseStore.enabledFeatures.includes(mod.id)}
          <ModuleControlRow
            module={mod}
            description={getModuleDescription(mod.id)}
            {enabled}
            {licensed}
            toggling={togglingModule === mod.id}
            onToggle={handleToggle}
          />
        {/each}
      </div>
    {/if}
  </section>
</div>
