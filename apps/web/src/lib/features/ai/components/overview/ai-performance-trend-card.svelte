<script lang="ts">
import * as m from "#lib/paraglide/messages";
import { Skeleton } from "@orbis/ui";
import { Sparkles } from "@orbis/icons";
import {
  Card,
  CardHeader,
  CardTitle,
  CardContent,
  CardAction,
} from "@orbis/ui/card";
import { ChartContainer, BarChart, type BarDatum } from "@orbis/ui/chart";

let {
  orgId,
  isLoading = false,
  metricsData = [],
}: {
  orgId: string;
  isLoading?: boolean;
  metricsData?: { label: string; requests: number; latencyMs: number }[];
} = $props();

const displayData = $derived(
  metricsData.length > 0
    ? metricsData
    : [
        { label: "08:00", requests: 0, latencyMs: 0 },
        { label: "10:00", requests: 0, latencyMs: 0 },
        { label: "12:00", requests: 0, latencyMs: 0 },
        { label: "14:00", requests: 0, latencyMs: 0 },
        { label: "16:00", requests: 0, latencyMs: 0 },
        { label: "18:00", requests: 0, latencyMs: 0 },
      ],
);

const bars = $derived<BarDatum[]>(
  displayData.map((d) => ({
    label: d.label,
    value: d.requests,
    displayValue: `${d.requests}`,
    secondaryValue: d.latencyMs,
    secondaryDisplay: `${d.latencyMs}ms`,
  })),
);
</script>

<Card class="font-sans">
  {#if isLoading}
    <CardContent class="p-5 h-56 flex items-center justify-center">
      <Skeleton class="h-full w-full rounded-lg animate-pulse" />
    </CardContent>
  {:else}
    <CardHeader class="py-4 px-5 border-b border-border/40">
      <div class="flex items-center gap-2">
        <Sparkles size={14} class="text-primary" />
        <CardTitle class="text-sm font-semibold">
          {m.ai_center_overview_trend_title()}
        </CardTitle>
      </div>

      <CardAction>
        <div class="flex items-center gap-4 text-[10px] text-muted-foreground font-semibold">
          <div class="flex items-center gap-1.5">
            <span class="h-2.5 w-2.5 rounded-sm bg-chart-1 inline-block"></span>
            <span>{m.ai_ui_requests()}</span>
          </div>
          <div class="flex items-center gap-1.5">
            <span class="h-2.5 w-2.5 rounded-sm bg-chart-2 inline-block"></span>
            <span>{m.ai_ui_latency()}</span>
          </div>
        </div>
      </CardAction>
    </CardHeader>

    <CardContent class="p-5">
      <ChartContainer>
        <BarChart
          data={bars}
          primaryLabel={m.ai_ui_requests()}
          secondaryLabel={m.ai_ui_latency()}
          primaryColor="var(--chart-1)"
          secondaryColor="var(--chart-2)"
          height={160}
        />
      </ChartContainer>
    </CardContent>
  {/if}
</Card>
