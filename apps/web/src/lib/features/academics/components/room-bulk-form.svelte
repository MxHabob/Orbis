<script lang="ts">
import { untrack } from "svelte";
import * as m from "$lib/paraglide/messages";
import { api, extractErrorMessage } from "$lib/api";
import { createRoomsQuery } from "$lib/features/academics/queries";
import { createOrgUnitsQuery } from "$lib/features/settings/queries";
import { getOrgUnitLocationPath } from "$lib/features/academics/room-location";
import { FormField } from "@orbis/ui";
import { Button } from "@orbis/ui/button";
import { Input } from "@orbis/ui/input";
import { Checkbox } from "@orbis/ui/checkbox";
import { Label } from "@orbis/ui/label";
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

type PadDigits = "1" | "2" | "3";
type SeparatorMode = "space" | "dash" | "none";
type RoomType =
  | "classroom"
  | "laboratory"
  | "lecture_hall"
  | "office"
  | "other";

interface GeneratedRoomPreview {
  index: number;
  numberLabel: string;
  nameAr: string;
  nameEn: string;
  isDuplicate: boolean;
}

let {
  orgId,
  defaultOrgUnitId = "",
  showHeader = true,
  onSuccess,
  onCancel,
}: {
  orgId: string;
  defaultOrgUnitId?: string;
  showHeader?: boolean;
  onSuccess: () => void;
  onCancel: () => void;
} = $props();

const MAX_BULK_COUNT = 200;
const QUICK_COUNTS = [5, 10, 20, 30, 50];

let count = $state<number>(10);
let startNumber = $state<number>(101);
let padDigits = $state<PadDigits>("1");
let separator = $state<SeparatorMode>("space");
let nameArTemplate = $state("قاعة");
let nameEnTemplate = $state("Room");
let roomType = $state<RoomType>("classroom");
let capacity = $state<number | null>(30);
let floor = $state<number | null>(null);
let orgUnitId = $state(untrack(() => defaultOrgUnitId || ""));
let isExamHall = $state(false);
let skipDuplicates = $state(true);

let isSubmitting = $state(false);
let progressCompleted = $state(0);
let progressTotal = $state(0);

const orgUnitsQuery = createOrgUnitsQuery(() => orgId);
const roomsQuery = createRoomsQuery(() => orgId);

const orgUnits = $derived(orgUnitsQuery.data ?? []);
const existingRooms = $derived(roomsQuery.data ?? []);

const orgUnitsById = $derived(
  new Map(orgUnits.map((unit) => [String(unit.id), unit])),
);
const locationUnits = $derived(
  orgUnits.filter((unit) =>
    ["branch", "building", "facility"].includes(unit.unit_type.toLowerCase()),
  ),
);

const selectedLocationName = $derived(
  orgUnitId ? getOrgUnitLocationPath(orgUnitId, orgUnitsById) : null,
);

const roomTypeLabels: Record<RoomType, string> = {
  classroom: m.common_rooms_type_classroom(),
  laboratory: m.common_rooms_type_laboratory(),
  lecture_hall: m.common_rooms_type_lecture_hall(),
  office: m.common_rooms_type_office(),
  other: m.common_rooms_type_other(),
};

const padLabels: Record<PadDigits, string> = {
  "1": m.common_rooms_bulk_pad_none(),
  "2": m.common_rooms_bulk_pad_2(),
  "3": m.common_rooms_bulk_pad_3(),
};

const separatorLabels: Record<SeparatorMode, string> = {
  space: m.common_rooms_bulk_sep_space(),
  dash: m.common_rooms_bulk_sep_dash(),
  none: m.common_rooms_bulk_sep_none(),
};

const presets: Array<{
  id: string;
  label: string;
  ar: string;
  en: string;
  type: RoomType;
  exam: boolean;
}> = [
  {
    id: "classroom",
    label: m.common_rooms_bulk_preset_classroom(),
    ar: "قاعة",
    en: "Room",
    type: "classroom",
    exam: false,
  },
  {
    id: "lab",
    label: m.common_rooms_bulk_preset_lab(),
    ar: "معمل",
    en: "Lab",
    type: "laboratory",
    exam: false,
  },
  {
    id: "lecture",
    label: m.common_rooms_bulk_preset_lecture(),
    ar: "مدرج",
    en: "Lecture Hall",
    type: "lecture_hall",
    exam: false,
  },
  {
    id: "exam",
    label: m.common_rooms_bulk_preset_exam(),
    ar: "لجنة",
    en: "Committee",
    type: "classroom",
    exam: true,
  },
];

function applyPreset(preset: (typeof presets)[number]) {
  nameArTemplate = preset.ar;
  nameEnTemplate = preset.en;
  roomType = preset.type;
  isExamHall = preset.exam;
}

function formatRoomNumber(num: number, digits: PadDigits): string {
  const str = String(num);
  if (digits === "2") return str.padStart(2, "0");
  if (digits === "3") return str.padStart(3, "0");
  return str;
}

function applyNamingPattern(
  template: string,
  formattedNum: string,
  sep: SeparatorMode,
): string {
  const trimmed = template.trim();
  if (!trimmed) return "";
  if (trimmed.includes("{n}")) {
    return trimmed.replaceAll("{n}", formattedNum);
  }
  const sepChar = sep === "space" ? " " : sep === "dash" ? "-" : "";
  return `${trimmed}${sepChar}${formattedNum}`;
}

const existingNamesInScope = $derived.by(() => {
  const names = new Set<string>();
  for (const room of existingRooms) {
    const roomUnitId = room.org_unit_id ? String(room.org_unit_id) : "";
    if (roomUnitId !== orgUnitId) continue;
    if (room.name?.trim()) names.add(room.name.trim().toLowerCase());
    if (room.name_ar?.trim()) names.add(room.name_ar.trim().toLowerCase());
  }
  return names;
});

const safeCount = $derived.by(() => {
  const parsed = Number(count);
  if (!Number.isFinite(parsed) || parsed < 1) return 0;
  return Math.min(Math.floor(parsed), MAX_BULK_COUNT);
});

const safeStart = $derived.by(() => {
  const parsed = Number(startNumber);
  return Number.isFinite(parsed) ? Math.floor(parsed) : 1;
});

const hasNamingTemplate = $derived(
  Boolean(nameArTemplate.trim() || nameEnTemplate.trim()),
);

const generatedRooms = $derived.by<GeneratedRoomPreview[]>(() => {
  if (safeCount <= 0 || !hasNamingTemplate) return [];
  const items: GeneratedRoomPreview[] = [];
  for (let i = 0; i < safeCount; i++) {
    const num = safeStart + i;
    const numberLabel = formatRoomNumber(num, padDigits);
    const nameAr = applyNamingPattern(nameArTemplate, numberLabel, separator);
    const nameEn = applyNamingPattern(nameEnTemplate, numberLabel, separator);
    const isDuplicate =
      (Boolean(nameAr) && existingNamesInScope.has(nameAr.toLowerCase())) ||
      (Boolean(nameEn) && existingNamesInScope.has(nameEn.toLowerCase()));
    items.push({
      index: i + 1,
      numberLabel,
      nameAr,
      nameEn,
      isDuplicate,
    });
  }
  return items;
});

const duplicateCount = $derived(
  generatedRooms.filter((item) => item.isDuplicate).length,
);

const roomsToCreate = $derived(
  skipDuplicates
    ? generatedRooms.filter((item) => !item.isDuplicate)
    : generatedRooms,
);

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
    parsedCount > MAX_BULK_COUNT
  ) {
    toast.error(m.common_rooms_bulk_error_count());
    return;
  }

  if (!hasNamingTemplate) {
    toast.error(m.common_rooms_bulk_error_name());
    return;
  }

  const targets = roomsToCreate;
  if (targets.length === 0) {
    toast.error(m.common_rooms_bulk_all_duplicates());
    return;
  }

  isSubmitting = true;
  progressTotal = targets.length;
  progressCompleted = 0;

  const BATCH_SIZE = 5;
  let createdCount = 0;
  let failedCount = 0;
  let lastError: unknown = null;

  const parsedCapacity =
    capacity !== null && capacity !== undefined && Number(capacity) > 0
      ? Math.floor(Number(capacity))
      : 30;
  const parsedFloor =
    floor !== null &&
    floor !== undefined &&
    String(floor).trim() !== "" &&
    Number.isFinite(Number(floor))
      ? Math.floor(Number(floor))
      : undefined;

  try {
    for (let i = 0; i < targets.length; i += BATCH_SIZE) {
      const batch = targets.slice(i, i + BATCH_SIZE);
      const results = await Promise.allSettled(
        batch.map((item) =>
          api.createRoom({
            name: item.nameEn || item.nameAr,
            name_ar: item.nameAr || undefined,
            capacity: parsedCapacity,
            room_type: roomType || "classroom",
            is_exam_hall: isExamHall,
            org_unit_id: orgUnitId || undefined,
            floor: parsedFloor,
          }),
        ),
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
      toast.success(m.common_rooms_bulk_success({ count: createdCount }));
      onSuccess();
    } else if (createdCount > 0 && failedCount > 0) {
      toast.warning(
        m.common_rooms_bulk_partial_warning({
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
        {m.common_rooms_bulk_title()}
      </SheetTitle>
    </SheetHeader>
  {/if}

  <div
    class="flex-1 overflow-y-auto p-6 flex flex-col gap-5 scrollbar-hide text-start"
  >
    <!-- Quick Presets -->
    <div class="flex flex-col gap-2">
      <span class="text-xs font-medium text-muted-foreground">
        {m.common_rooms_bulk_presets_label()}
      </span>
      <div class="flex flex-wrap gap-1.5">
        {#each presets as preset (preset.id)}
          {@const active =
            nameArTemplate.trim() === preset.ar &&
            nameEnTemplate.trim() === preset.en &&
            roomType === preset.type &&
            isExamHall === preset.exam}
          <Button
            type="button"
            size="sm"
            variant={active ? "secondary" : "outline"}
            class="h-7 px-2.5 text-xs rounded-md"
            disabled={isSubmitting}
            onclick={() => applyPreset(preset)}
          >
            {preset.label}
          </Button>
        {/each}
      </div>
    </div>

    <!-- Count & Numbering -->
    <div class="rounded-lg border border-border/60 bg-card/40 p-4 flex flex-col gap-4">
      <div class="grid grid-cols-1 md:grid-cols-2 gap-4">
        <FormField
          id="bulk_room_count"
          label={m.common_rooms_bulk_count_label()}
          required
        >
          {#snippet children()}
            <div class="flex flex-col gap-2">
              <Input
                id="bulk_room_count"
                type="number"
                min={1}
                max={MAX_BULK_COUNT}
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
          id="bulk_room_start"
          label={m.common_rooms_bulk_start_label()}
          required
        >
          {#snippet children()}
            <div class="flex flex-col gap-2">
              <Input
                id="bulk_room_start"
                type="number"
                min={0}
                bind:value={startNumber}
                disabled={isSubmitting}
              />
              <div class="flex flex-wrap gap-1">
                {#each [1, 101, 201, 301] as presetStart (presetStart)}
                  <button
                    type="button"
                    disabled={isSubmitting}
                    onclick={() => (startNumber = presetStart)}
                    class="px-2 py-0.5 text-[11px] font-medium rounded border transition-colors {Number(
                      startNumber,
                    ) === presetStart
                      ? 'bg-primary text-primary-foreground border-primary'
                      : 'bg-background text-muted-foreground border-border/60 hover:bg-muted'}"
                  >
                    {presetStart}
                  </button>
                {/each}
              </div>
            </div>
          {/snippet}
        </FormField>
      </div>

      <!-- Naming Pattern -->
      <div class="grid grid-cols-1 md:grid-cols-2 gap-4">
        <FormField
          id="bulk_name_ar"
          label={m.common_rooms_bulk_name_ar_label()}
        >
          {#snippet children()}
            <Input
              id="bulk_name_ar"
              type="text"
              dir="rtl"
              bind:value={nameArTemplate}
              placeholder={m.common_rooms_bulk_name_ar_placeholder({ n: "{n}" })}
              disabled={isSubmitting}
            />
          {/snippet}
        </FormField>

        <FormField
          id="bulk_name_en"
          label={m.common_rooms_bulk_name_en_label()}
        >
          {#snippet children()}
            <Input
              id="bulk_name_en"
              type="text"
              dir="ltr"
              bind:value={nameEnTemplate}
              placeholder={m.common_rooms_bulk_name_en_placeholder({ n: "{n}" })}
              disabled={isSubmitting}
            />
          {/snippet}
        </FormField>
      </div>

      <div class="grid grid-cols-1 md:grid-cols-2 gap-4">
        <FormField
          id="bulk_pad_digits"
          label={m.common_rooms_bulk_pad_label()}
        >
          {#snippet children()}
            <Select
              type="single"
              value={padDigits}
              onValueChange={(v) => (padDigits = (v as PadDigits) || "1")}
              disabled={isSubmitting}
            >
              <SelectTrigger id="bulk_pad_digits" class="h-9 text-sm w-full">
                {padLabels[padDigits]}
              </SelectTrigger>
              <SelectContent>
                <SelectItem value="1">{padLabels["1"]}</SelectItem>
                <SelectItem value="2">{padLabels["2"]}</SelectItem>
                <SelectItem value="3">{padLabels["3"]}</SelectItem>
              </SelectContent>
            </Select>
          {/snippet}
        </FormField>

        <FormField
          id="bulk_separator"
          label={m.common_rooms_bulk_sep_label()}
        >
          {#snippet children()}
            <Select
              type="single"
              value={separator}
              onValueChange={(v) => (separator = (v as SeparatorMode) || "space")}
              disabled={isSubmitting}
            >
              <SelectTrigger id="bulk_separator" class="h-9 text-sm w-full">
                {separatorLabels[separator]}
              </SelectTrigger>
              <SelectContent>
                <SelectItem value="space">{separatorLabels.space}</SelectItem>
                <SelectItem value="dash">{separatorLabels.dash}</SelectItem>
                <SelectItem value="none">{separatorLabels.none}</SelectItem>
              </SelectContent>
            </Select>
          {/snippet}
        </FormField>
      </div>

      <p class="text-xs text-muted-foreground">
        {m.common_rooms_bulk_naming_hint({ n: "{n}" })}
      </p>
    </div>

    <!-- Branch / Location & Shared Attributes -->
    <div class="grid grid-cols-1 md:grid-cols-2 gap-4">
      <FormField
        id="bulk_room_location"
        label={m.common_rooms_col_location()}
      >
        {#snippet children()}
          <Select
            type="single"
            value={orgUnitId || "unassigned"}
            onValueChange={(value) =>
              (orgUnitId = value === "unassigned" ? "" : value ?? "")
            }
            disabled={isSubmitting || orgUnitsQuery.isLoading || orgUnitsQuery.isError}
          >
            <SelectTrigger id="bulk_room_location" class="h-9 text-sm w-full">
              {selectedLocationName || m.common_org_unit_none()}
            </SelectTrigger>
            <SelectContent>
              <SelectItem value="unassigned">{m.common_org_unit_none()}</SelectItem>
              {#each locationUnits as unit (unit.id)}
                <SelectItem value={String(unit.id)}>
                  {getOrgUnitLocationPath(String(unit.id), orgUnitsById) || unit.name}
                </SelectItem>
              {/each}
            </SelectContent>
          </Select>
        {/snippet}
      </FormField>

      <FormField
        id="bulk_room_type"
        label={m.common_rooms_type_label()}
        required
      >
        {#snippet children()}
          <Select
            type="single"
            value={roomType}
            onValueChange={(v) => (roomType = (v as RoomType) || "classroom")}
            disabled={isSubmitting}
          >
            <SelectTrigger id="bulk_room_type" class="h-9 text-sm w-full">
              {roomTypeLabels[roomType]}
            </SelectTrigger>
            <SelectContent>
              <SelectItem value="classroom">{roomTypeLabels.classroom}</SelectItem>
              <SelectItem value="laboratory">{roomTypeLabels.laboratory}</SelectItem>
              <SelectItem value="lecture_hall">{roomTypeLabels.lecture_hall}</SelectItem>
              <SelectItem value="office">{roomTypeLabels.office}</SelectItem>
              <SelectItem value="other">{roomTypeLabels.other}</SelectItem>
            </SelectContent>
          </Select>
        {/snippet}
      </FormField>
    </div>

    <div class="grid grid-cols-1 md:grid-cols-2 gap-4">
      <FormField
        id="bulk_room_capacity"
        label={m.common_rooms_col_capacity()}
      >
        {#snippet children()}
          <Input
            id="bulk_room_capacity"
            type="number"
            min={1}
            bind:value={capacity}
            placeholder={m.common_rooms_placeholder_capacity()}
            disabled={isSubmitting}
          />
        {/snippet}
      </FormField>

      <FormField
        id="bulk_room_floor"
        label={m.common_rooms_label_floor()}
      >
        {#snippet children()}
          <Input
            id="bulk_room_floor"
            type="number"
            bind:value={floor}
            placeholder={m.common_rooms_placeholder_floor()}
            disabled={isSubmitting}
          />
        {/snippet}
      </FormField>
    </div>

    <p class="text-xs text-muted-foreground -mt-2">
      {#if orgUnitsQuery.isError}
        {extractErrorMessage(orgUnitsQuery.error)}
      {:else if !orgUnitsQuery.isLoading && locationUnits.length === 0}
        {m.common_rooms_no_locations()}
      {:else}
        {m.common_rooms_location_hint()}
      {/if}
    </p>

    <div class="space-y-1">
      <div class="flex items-center gap-2 rounded-lg border border-border/60 px-3 py-2.5">
        <Checkbox
          id="bulk_room_exam_hall"
          bind:checked={isExamHall}
          disabled={isSubmitting}
        />
        <Label for="bulk_room_exam_hall" class="cursor-pointer text-sm font-medium">
          {m.common_rooms_exam_committee()}
        </Label>
      </div>
      <p class="ps-6 text-xs text-muted-foreground">
        {m.common_rooms_exam_committee_help()}
      </p>
    </div>

    <!-- Live Preview -->
    <div class="rounded-lg border border-border/60 bg-muted/20 p-3.5 flex flex-col gap-3">
      <div class="flex items-center justify-between gap-2 flex-wrap">
        <div class="flex items-center gap-2">
          <span class="text-xs font-semibold text-foreground">
            {m.common_rooms_bulk_preview_title()}
          </span>
          <Badge variant="secondary" class="text-[11px] font-mono">
            {roomsToCreate.length} / {generatedRooms.length}
          </Badge>
        </div>

        {#if duplicateCount > 0}
          <label class="flex items-center gap-2 cursor-pointer text-xs text-foreground">
            <Checkbox
              id="bulk_skip_duplicates"
              bind:checked={skipDuplicates}
              disabled={isSubmitting}
            />
            <span>{m.common_rooms_bulk_skip_duplicates()}</span>
          </label>
        {/if}
      </div>

      {#if duplicateCount > 0}
        <div class="rounded-md bg-warning/10 border border-warning/30 px-3 py-2 text-xs text-warning-foreground">
          {m.common_rooms_bulk_duplicates_warning({ count: duplicateCount })}
        </div>
      {/if}

      {#if generatedRooms.length === 0}
        <p class="text-xs text-muted-foreground py-3 text-center">
          {m.common_rooms_bulk_preview_empty()}
        </p>
      {:else}
        <div class="max-h-44 overflow-y-auto rounded-md border border-border/50 bg-background divide-y divide-border/40">
          {#each generatedRooms as item (item.index)}
            <div
              class="flex items-center justify-between gap-3 px-3 py-1.5 text-xs {item.isDuplicate &&
              skipDuplicates
                ? 'opacity-50'
                : ''}"
            >
              <div class="flex items-center gap-2 min-w-0">
                <span class="font-mono text-[11px] text-muted-foreground w-7 shrink-0">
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
              {#if item.isDuplicate}
                <Badge variant="outline" class="text-[10px] border-warning/50 text-warning shrink-0">
                  {m.common_rooms_bulk_duplicate_badge()}
                </Badge>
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
            {m.common_rooms_bulk_creating({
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
      disabled={
        isSubmitting ||
        orgUnitsQuery.isLoading ||
        orgUnitsQuery.isError ||
        roomsToCreate.length === 0
      }
    >
      {#if isSubmitting}
        {m.common_rooms_bulk_creating({
          completed: progressCompleted,
          total: progressTotal,
        })}
      {:else}
        {m.common_rooms_bulk_action({ count: roomsToCreate.length })}
      {/if}
    </Button>
  </div>
</form>
