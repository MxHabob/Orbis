<script lang="ts">
import * as m from "$lib/paraglide/messages";
import { api, extractErrorMessage, type CreateSectionRequest } from "$lib/api";
import { createOrgUnitsQuery } from "$lib/features/settings/queries";
import { FormField } from "@orbis/ui";
import { Button } from "@orbis/ui/button";
import { Input } from "@orbis/ui/input";
import { Badge } from "@orbis/ui/badge";
import { Progress } from "@orbis/ui/progress";
import { SheetHeader, SheetTitle } from "@orbis/ui/sheet";
import {
  Select,
  SelectTrigger,
  SelectContent,
  SelectItem,
} from "@orbis/ui/select";
import { toast } from "@orbis/ui";

type SuffixStyle = "letters_ar" | "letters_en" | "numbers";

interface GeneratedSectionPreview {
  index: number;
  nameAr: string;
  nameEn: string;
  code: string;
}

let {
  orgId,
  showHeader = true,
  onSuccess,
  onCancel,
}: {
  orgId: string;
  showHeader?: boolean;
  onSuccess: () => void;
  onCancel: () => void;
} = $props();

const MAX_COUNT = 50;
const QUICK_COUNTS = [2, 3, 4, 6, 8];
const ARABIC_LETTERS = [
  "أ",
  "ب",
  "ج",
  "د",
  "هـ",
  "و",
  "ز",
  "ح",
  "ط",
  "ي",
  "ك",
  "ل",
  "م",
  "ن",
  "س",
  "ع",
  "ف",
  "ص",
  "ق",
  "ر",
];

let count = $state<number>(4);
let suffixStyle = $state<SuffixStyle>("letters_ar");
let prefixAr = $state("الأول");
let prefixEn = $state("Grade 1");
let codePrefix = $state("G1");
let unitId = $state("");
let gradeLevel = $state("1");
let track = $state("");
let capacity = $state<number>(30);

let isSubmitting = $state(false);
let progressCompleted = $state(0);
let progressTotal = $state(0);

const unitsQuery = createOrgUnitsQuery(() => orgId);
const units = $derived(unitsQuery.data ?? []);
const effectiveUnitId = $derived(
  unitId || (units[0]?.id ? String(units[0].id) : ""),
);

const styleLabels: Record<SuffixStyle, string> = {
  letters_ar: m.academics_class_bulk_style_letters_ar(),
  letters_en: m.academics_class_bulk_style_letters_en(),
  numbers: m.academics_class_bulk_style_numbers(),
};

function getSuffix(
  index: number,
  style: SuffixStyle,
): { ar: string; en: string; code: string } {
  if (style === "letters_ar") {
    const ar = ARABIC_LETTERS[index] ?? String(index + 1);
    const en = index < 26 ? String.fromCharCode(65 + index) : String(index + 1);
    return { ar, en, code: en };
  }
  if (style === "letters_en") {
    const en = index < 26 ? String.fromCharCode(65 + index) : String(index + 1);
    return { ar: en, en, code: en };
  }
  const num = String(index + 1);
  return { ar: num, en: num, code: num };
}

const safeCount = $derived.by(() => {
  const parsed = Number(count);
  if (!Number.isFinite(parsed) || parsed < 1) return 0;
  return Math.min(Math.floor(parsed), MAX_COUNT);
});

const hasPrefix = $derived(Boolean(prefixAr.trim() || prefixEn.trim()));

const generatedSections = $derived.by<GeneratedSectionPreview[]>(() => {
  if (safeCount <= 0 || !hasPrefix) return [];
  const items: GeneratedSectionPreview[] = [];
  for (let i = 0; i < safeCount; i++) {
    const suffix = getSuffix(i, suffixStyle);
    const nameAr = prefixAr.trim() ? `${prefixAr.trim()} - ${suffix.ar}` : "";
    const nameEn = prefixEn.trim() ? `${prefixEn.trim()} - ${suffix.en}` : "";
    const code = codePrefix.trim() ? `${codePrefix.trim()}-${suffix.code}` : "";
    items.push({
      index: i + 1,
      nameAr,
      nameEn,
      code,
    });
  }
  return items;
});

const progressPercent = $derived(
  progressTotal > 0 ? Math.round((progressCompleted / progressTotal) * 100) : 0,
);

async function handleSubmit(e: SubmitEvent) {
  e.preventDefault();
  if (isSubmitting) return;

  const parsedCount = Number(count);
  if (
    !Number.isFinite(parsedCount) ||
    parsedCount < 1 ||
    parsedCount > MAX_COUNT
  ) {
    toast.error(m.academics_class_bulk_error_count());
    return;
  }

  if (!hasPrefix) {
    toast.error(m.academics_class_bulk_error_name());
    return;
  }

  if (!effectiveUnitId) {
    toast.error(m.shared_ui_organizational_unit_required());
    return;
  }

  const targets = generatedSections;
  if (targets.length === 0) return;

  isSubmitting = true;
  progressTotal = targets.length;
  progressCompleted = 0;

  const BATCH_SIZE = 5;
  let createdCount = 0;
  let failedCount = 0;
  let lastError: unknown = null;

  const safeCapacity =
    Number.isFinite(Number(capacity)) && Number(capacity) > 0
      ? Math.floor(Number(capacity))
      : 30;

  try {
    for (let i = 0; i < targets.length; i += BATCH_SIZE) {
      const batch = targets.slice(i, i + BATCH_SIZE);
      const results = await Promise.allSettled(
        batch.map((item) => {
          const req: CreateSectionRequest = {
            unit_id: effectiveUnitId,
            name: item.nameEn || item.nameAr,
            name_ar: item.nameAr || undefined,
            code: item.code || undefined,
            capacity: safeCapacity,
            level: gradeLevel.trim() || "1",
            track: track.trim() || undefined,
          };
          return api.createSection(req);
        }),
      );

      for (const result of results) {
        if (result.status === "fulfilled") {
          createdCount++;
        } else {
          failedCount++;
          lastError = result.reason;
        }
      }
      progressCompleted = Math.min(targets.length, i + batch.length);
    }

    if (createdCount > 0 && failedCount === 0) {
      toast.success(m.academics_class_bulk_success({ count: createdCount }));
      onSuccess();
    } else if (createdCount > 0 && failedCount > 0) {
      toast.warning(
        m.academics_class_bulk_partial_warning({
          created: createdCount,
          failed: failedCount,
        }),
      );
      onSuccess();
    } else {
      toast.error(extractErrorMessage(lastError));
    }
  } finally {
    isSubmitting = false;
  }
}
</script>

<form
  onsubmit={handleSubmit}
  class="flex flex-col h-full overflow-hidden gap-0"
>
  {#if showHeader}
    <SheetHeader
      class="text-start select-none px-6 py-4 border-b border-border/40 shrink-0"
    >
      <SheetTitle class="text-xl font-bold text-foreground">
        {m.academics_class_bulk_title()}
      </SheetTitle>
    </SheetHeader>
  {/if}

  <div
    class="flex-1 overflow-y-auto p-6 flex flex-col gap-5 scrollbar-hide text-start"
  >
    <div class="rounded-lg border border-border/60 bg-card/40 p-4 flex flex-col gap-4">
      <div class="grid grid-cols-1 md:grid-cols-2 gap-4">
        <FormField
          id="bulk_class_count"
          label={m.academics_class_bulk_count_label()}
          required
        >
          {#snippet children()}
            <div class="flex flex-col gap-2">
              <Input
                id="bulk_class_count"
                type="number"
                min={1}
                max={MAX_COUNT}
                bind:value={count}
                disabled={isSubmitting}
              />
              <div class="flex flex-wrap gap-1">
                {#each QUICK_COUNTS as presetCount (presetCount)}
                  <button
                    type="button"
                    disabled={isSubmitting}
                    onclick={() => (count = presetCount)}
                    class="px-2 py-0.5 text-[11px] font-medium rounded border transition-colors {Number(
                      count,
                    ) === presetCount
                      ? 'bg-primary text-primary-foreground border-primary'
                      : 'bg-background text-muted-foreground border-border/60 hover:bg-muted'}"
                  >
                    {presetCount}
                  </button>
                {/each}
              </div>
            </div>
          {/snippet}
        </FormField>

        <FormField
          id="bulk_class_style"
          label={m.academics_class_bulk_style_label()}
        >
          {#snippet children()}
            <Select
              type="single"
              value={suffixStyle}
              onValueChange={(v) =>
                (suffixStyle = (v as SuffixStyle) || "letters_ar")
              }
              disabled={isSubmitting}
            >
              <SelectTrigger id="bulk_class_style" class="h-9 text-sm w-full">
                {styleLabels[suffixStyle]}
              </SelectTrigger>
              <SelectContent>
                <SelectItem value="letters_ar">{styleLabels.letters_ar}</SelectItem>
                <SelectItem value="letters_en">{styleLabels.letters_en}</SelectItem>
                <SelectItem value="numbers">{styleLabels.numbers}</SelectItem>
              </SelectContent>
            </Select>
          {/snippet}
        </FormField>
      </div>

      <div class="grid grid-cols-1 md:grid-cols-2 gap-4">
        <FormField
          id="bulk_class_prefix_ar"
          label={m.academics_class_bulk_prefix_ar_label()}
        >
          {#snippet children()}
            <Input
              id="bulk_class_prefix_ar"
              type="text"
              dir="rtl"
              bind:value={prefixAr}
              disabled={isSubmitting}
            />
          {/snippet}
        </FormField>

        <FormField
          id="bulk_class_prefix_en"
          label={m.academics_class_bulk_prefix_en_label()}
        >
          {#snippet children()}
            <Input
              id="bulk_class_prefix_en"
              type="text"
              dir="ltr"
              bind:value={prefixEn}
              disabled={isSubmitting}
            />
          {/snippet}
        </FormField>
      </div>
    </div>

    {#if units.length > 0}
      <FormField id="bulk_class_unit" label={m.common_word_unit()}>
        {#snippet children()}
          <Select
            type="single"
            value={effectiveUnitId}
            onValueChange={(v) => (unitId = v ?? "")}
            disabled={isSubmitting}
          >
            <SelectTrigger id="bulk_class_unit" class="h-9 text-sm w-full">
              {units.find((u) => String(u.id) === effectiveUnitId)?.name_ar ||
                units.find((u) => String(u.id) === effectiveUnitId)?.name ||
                m.common_word_unit()}
            </SelectTrigger>
            <SelectContent class="[--orbis-overlay-max-height:13rem]">
              {#each units as u (u.id)}
                <SelectItem value={String(u.id)}>
                  {u.name_ar || u.name}
                </SelectItem>
              {/each}
            </SelectContent>
          </Select>
        {/snippet}
      </FormField>
    {/if}

    <div class="grid grid-cols-1 md:grid-cols-3 gap-4">
      <FormField
        id="bulk_class_code_prefix"
        label={m.academics_class_bulk_code_prefix_label()}
      >
        {#snippet children()}
          <Input
            id="bulk_class_code_prefix"
            type="text"
            dir="ltr"
            bind:value={codePrefix}
            placeholder={m.academics_class_placeholder_code()}
            disabled={isSubmitting}
          />
        {/snippet}
      </FormField>

      <FormField
        id="bulk_class_grade"
        label={m.common_class_label_grade()}
      >
        {#snippet children()}
          <Input
            id="bulk_class_grade"
            type="text"
            bind:value={gradeLevel}
            placeholder={m.academics_class_placeholder_grade()}
            disabled={isSubmitting}
          />
        {/snippet}
      </FormField>

      <FormField
        id="bulk_class_capacity"
        label={m.academics_class_label_capacity()}
        required
      >
        {#snippet children()}
          <Input
            id="bulk_class_capacity"
            type="number"
            min={1}
            step={1}
            bind:value={capacity}
            disabled={isSubmitting}
          />
        {/snippet}
      </FormField>
    </div>

    <FormField
      id="bulk_class_track"
      label={m.settings_general_educational_track()}
    >
      {#snippet children()}
        <Input
          id="bulk_class_track"
          type="text"
          bind:value={track}
          disabled={isSubmitting}
        />
      {/snippet}
    </FormField>

    <!-- Preview -->
    <div class="rounded-lg border border-border/60 bg-muted/20 p-3.5 flex flex-col gap-3">
      <div class="flex items-center justify-between gap-2">
        <span class="text-xs font-semibold text-foreground">
          {m.academics_class_bulk_preview_title()}
        </span>
        <Badge variant="secondary" class="text-[11px] font-mono">
          {generatedSections.length}
        </Badge>
      </div>

      {#if generatedSections.length > 0}
        <div class="max-h-40 overflow-y-auto rounded-md border border-border/50 bg-background divide-y divide-border/40">
          {#each generatedSections as item (item.index)}
            <div class="flex items-center justify-between gap-3 px-3 py-1.5 text-xs">
              <div class="flex items-center gap-2 min-w-0">
                <span class="font-mono text-[11px] text-muted-foreground w-6 shrink-0">
                  #{item.index}
                </span>
                <span class="font-medium text-foreground truncate">
                  {item.nameAr || item.nameEn}
                </span>
                {#if item.nameAr && item.nameEn}
                  <span class="text-muted-foreground truncate" dir="ltr">
                    ({item.nameEn})
                  </span>
                {/if}
              </div>
              {#if item.code}
                <span class="font-mono text-[11px] text-muted-foreground shrink-0">
                  {item.code}
                </span>
              {/if}
            </div>
          {/each}
        </div>
      {/if}
    </div>

    {#if isSubmitting}
      <div class="flex flex-col gap-1.5 rounded-lg border border-border/60 bg-card p-3">
        <div class="flex items-center justify-between text-xs font-medium">
          <span>
            {m.academics_class_bulk_creating({
              completed: progressCompleted,
              total: progressTotal,
            })}
          </span>
          <span class="font-mono">{progressPercent}%</span>
        </div>
        <Progress value={progressPercent} class="h-2" />
      </div>
    {/if}
  </div>

  <!-- Actions -->
  <div
    class="px-6 py-3 border-t border-border/40 flex gap-2 justify-end shrink-0 bg-background/50"
  >
    <Button
      type="button"
      variant="ghost"
      onclick={onCancel}
      disabled={isSubmitting}
    >
      {m.common_action_cancel()}
    </Button>
    <Button
      type="submit"
      variant="lime"
      class="font-semibold px-6"
      disabled={isSubmitting || generatedSections.length === 0}
    >
      {#if isSubmitting}
        {m.academics_class_bulk_creating({
          completed: progressCompleted,
          total: progressTotal,
        })}
      {:else}
        {m.academics_class_bulk_action({ count: generatedSections.length })}
      {/if}
    </Button>
  </div>
</form>
