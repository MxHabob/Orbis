<script lang="ts">
import * as m from "$lib/paraglide/messages";
import { Skeleton } from "@orbis/ui";
import {
  Card,
  CardHeader,
  CardTitle,
  CardContent,
  CardFooter,
} from "@orbis/ui/card";
import {
  Select,
  SelectContent,
  SelectItem,
  SelectTrigger,
} from "@orbis/ui/select";
import { ChartContainer, DonutChart, type DonutSlice } from "@orbis/ui/chart";
import { formatNumber } from "$lib/core/i18n";
import { createAcademicIntelligenceQuery } from "$lib/features/academics/queries";
import DragIndicator from "../components/drag-indicator.svelte";

let {
  orgId,
  selectedClass = "all",
  selectedTerm = "all",
  period = "this-year",
  isEditing = false,
}: {
  orgId: string;
  selectedClass?: string;
  selectedTerm?: string;
  period?: string;
  isEditing?: boolean;
} = $props();

const intelligenceQuery = createAcademicIntelligenceQuery(
  () => orgId,
  () => (selectedTerm !== "all" ? selectedTerm : undefined),
  () => selectedClass,
);

const g = $derived(intelligenceQuery.data?.gender_distribution);
const totalStudents = $derived(
  (g?.male ?? 0) + (g?.female ?? 0) + (g?.other ?? 0),
);

let selectedGender = $state<string>("all");

const slices = $derived<DonutSlice[]>([
  {
    label: m.common_form_male(),
    value: g?.male ?? 0,
    color: "var(--chart-1)",
  },
  {
    label: m.common_form_female(),
    value: g?.female ?? 0,
    color: "color-mix(in srgb, var(--chart-1) 52%, var(--background))",
  },
  ...(g?.other
    ? [
        {
          label: m.common_rooms_type_other(),
          value: g.other,
          color: "color-mix(in srgb, var(--chart-1) 26%, var(--background))",
        },
      ]
    : []),
]);

const activeSliceIndex = $derived(
  selectedGender === "male"
    ? 0
    : selectedGender === "female"
      ? 1
      : selectedGender === "other" && (g?.other ?? 0) > 0
        ? 2
        : null,
);
</script>

<Card class="h-full min-h-[265px] font-sans flex flex-col justify-between">
  {#if intelligenceQuery.isLoading}
    <CardContent class="p-5 flex items-center justify-center flex-1">
      <Skeleton class="h-44 w-44 rounded-full" />
    </CardContent>
  {:else}
    <CardHeader class="h-13 px-5 py-0 border-b border-border/40 gap-2">
      <div class="flex items-center gap-2 min-w-0">
        <CardTitle class="text-sm font-semibold text-foreground truncate">
          {m.common_gender_dist_title()}
        </CardTitle>
        {#if isEditing}<DragIndicator />{/if}
      </div>

      <Select type="single" bind:value={selectedGender}>
        <SelectTrigger class="h-7 w-32 text-xs bg-background shrink-0">
          <span class="flex items-center gap-1.5 truncate">
            {#if selectedGender === "male"}
              <span class="h-2 w-2 rounded-[2px] shrink-0" style="background-color: var(--chart-1);"></span>
              <span class="truncate">{m.common_form_male()}</span>
            {:else if selectedGender === "female"}
              <span
                class="h-2 w-2 rounded-[2px] shrink-0"
                style="background-color: color-mix(in srgb, var(--chart-1) 52%, var(--background));"
              ></span>
              <span class="truncate">{m.common_form_female()}</span>
            {:else}
              <span class="truncate">{m.common_word_students()}</span>
            {/if}
          </span>
        </SelectTrigger>
        <SelectContent>
          <SelectItem value="all">{m.common_word_students()}</SelectItem>
          <SelectItem value="male">{m.common_form_male()}</SelectItem>
          <SelectItem value="female">{m.common_form_female()}</SelectItem>
        </SelectContent>
      </Select>
    </CardHeader>

    <CardContent class="py-3 flex-1 flex items-center justify-center">
      <ChartContainer>
        <DonutChart
          data={slices}
          centerValue={formatNumber(totalStudents)}
          centerLabel={m.common_word_students()}
          activeIndex={activeSliceIndex}
          size={184}
        />
      </ChartContainer>
    </CardContent>

    <CardFooter class="justify-center gap-5 border-t border-border/40 py-2.5 text-xs">
      {#each slices as slice}
        <div class="flex items-center gap-1.5">
          <span class="h-2.5 w-2.5 rounded-[2px]" style="background-color: {slice.color};"></span>
          <span class="text-muted-foreground">{slice.label}</span>
          <span class="font-mono font-semibold text-foreground tabular-nums">{formatNumber(slice.value)}</span>
        </div>
      {/each}
    </CardFooter>
  {/if}
</Card>
