<!--
  @component StudentMetricCard
  S.C.R.A.P.S. metric card for student overview & subpages.
  Clean typography, tabular mono KPI, subtle tone accent, optional progress bar, and native link support.
-->
<script lang="ts">
import type { Component, Snippet } from "svelte";
import { localizeHref } from "$lib/paraglide/runtime";
import { Card } from "@orbis/ui/card";
import { Skeleton } from "@orbis/ui/skeleton";

type MetricTone = "primary" | "success" | "warning" | "danger" | "neutral";

const toneStyles: Record<
  MetricTone,
  { icon: string; value: string; bar: string; accent: string }
> = {
  primary: {
    icon: "text-primary/80",
    value: "text-foreground",
    bar: "bg-primary",
    accent: "border-t-2 border-t-primary/70",
  },
  success: {
    icon: "text-emerald-600 dark:text-emerald-400",
    value: "text-emerald-600 dark:text-emerald-400",
    bar: "bg-emerald-500",
    accent: "border-t-2 border-t-emerald-500/70",
  },
  warning: {
    icon: "text-amber-600 dark:text-amber-400",
    value: "text-amber-600 dark:text-amber-400",
    bar: "bg-amber-500",
    accent: "border-t-2 border-t-amber-500/70",
  },
  danger: {
    icon: "text-destructive",
    value: "text-destructive",
    bar: "bg-rose-500",
    accent: "border-t-2 border-t-rose-500/70",
  },
  neutral: {
    icon: "text-muted-foreground",
    value: "text-foreground",
    bar: "bg-muted-foreground/50",
    accent: "",
  },
};

let {
  title,
  value,
  icon,
  tone = "primary",
  loading = false,
  progress,
  href,
  children,
}: {
  title: string;
  value: string;
  icon: Component<{ class?: string; size?: number }>;
  tone?: MetricTone;
  loading?: boolean;
  progress?: number;
  href?: string;
  children?: Snippet;
} = $props();

const Icon = $derived(icon);
const clampedProgress = $derived(
  progress != null ? Math.max(0, Math.min(100, Math.round(progress))) : null,
);
</script>

{#snippet cardBody()}
  <Card
    class="flex h-full min-h-26 min-w-0 flex-col justify-between gap-2.5 rounded-md border-border/80 bg-card p-4 shadow-none transition-colors {toneStyles[tone].accent} {href
      ? 'hover:border-primary/40 hover:bg-muted/20 cursor-pointer'
      : ''}"
  >
    <div class="flex items-center justify-between gap-2">
      <p class="truncate text-xs font-medium text-muted-foreground">{title}</p>
      <Icon size={14} class="shrink-0 {toneStyles[tone].icon}" />
    </div>

    {#if loading}
      <Skeleton class="h-7 w-24 rounded-md" />
    {:else}
      <p
        class="truncate text-2xl font-bold font-mono tabular-nums leading-none {toneStyles[tone].value}"
      >
        {value}
      </p>
    {/if}

    {#if clampedProgress !== null && !loading}
      <div class="h-1.5 w-full overflow-hidden rounded-full bg-muted">
        <div
          class="h-full rounded-full transition-all {toneStyles[tone].bar}"
          style:width="{clampedProgress}%"
        ></div>
      </div>
    {/if}

    {#if children && !loading}
      <div class="min-h-4 text-[11px] text-muted-foreground">
        {@render children()}
      </div>
    {/if}
  </Card>
{/snippet}

{#if href}
  <a href={localizeHref(href)} class="block h-full">
    {@render cardBody()}
  </a>
{:else}
  {@render cardBody()}
{/if}
