<script lang="ts">
import { LoadingIndicator, toast } from "@orbis/ui";
import * as m from "$lib/paraglide/messages";
import {
  api,
  extractErrorMessage,
  queryKeys,
  type OrgUnitDto,
  type RoomDto,
} from "$lib/api";
import { createOrgUnitsQuery } from "$lib/features/settings/queries";
import {
  createOnboardingRoomsQuery,
  useOnboardingQueryClient,
} from "../onboarding-queries";
import { Button } from "@orbis/ui/button";
import { Input } from "@orbis/ui/input";
import { Label } from "@orbis/ui/label";
import { Checkbox } from "@orbis/ui/checkbox";
import { Badge } from "@orbis/ui/badge";
import {
  Select,
  SelectTrigger,
  SelectContent,
  SelectItem,
} from "@orbis/ui/select";
import { BuildingOffice, Pin } from "@orbis/icons";
import OnboardingSection from "../onboarding-section.svelte";
import OnboardingPresetBar from "../components/onboarding-preset-bar.svelte";
import { refreshOnboardingState } from "../refresh-onboarding-state";
import { BilingualNameFields } from "@orbis/ui/bilingual-name-fields";
import { suggestLocalTranslation } from "$lib/shared/translation/local-engine";
import DeleteRecordButton from "../components/delete-record-button.svelte";

let { orgId }: { orgId: string } = $props();

const queryClient = useOnboardingQueryClient();
const unitsQuery = createOrgUnitsQuery(() => orgId);
const roomsQuery = createOnboardingRoomsQuery(() => orgId);

const orgUnits = $derived(unitsQuery.data ?? []);
const rooms = $derived(roomsQuery.data ?? []);
const isLoading = $derived(unitsQuery.isLoading || roomsQuery.isLoading);

let isSubmittingUnit = $state(false);
let isSubmittingRoom = $state(false);

// Branch Creation State
let unitName = $state("");
let unitNameAr = $state("");
let unitCode = $state("");
let unitType = $state("branch");
let unitCapacity = $state<number>(0);

// Room Creation State
let roomName = $state("");
let roomNameAr = $state("");
let roomType = $state("classroom");
let roomCapacity = $state<number>(30);
let isExamHall = $state(false);

const ROOM_TYPES = [
  { value: "classroom", label: m.onboarding_room_type_classroom() },
  { value: "lab", label: m.onboarding_room_type_lab() },
  { value: "auditorium", label: m.onboarding_room_type_auditorium() },
  { value: "library", label: m.onboarding_room_type_library() },
  { value: "sports_hall", label: m.onboarding_room_type_sports_hall() },
  { value: "other", label: m.onboarding_room_type_other() },
];

function applyBranchPreset() {
  unitCode = `BR-${String(orgUnits.length + 1).padStart(2, "0")}`;
  unitType = "branch";
  unitCapacity = 500;
}

function applyRoomPreset() {
  roomName = `R-${String(rooms.length + 101).padStart(3, "0")}`;
  roomType = "classroom";
  roomCapacity = 30;
}

async function invalidateStructure() {
  await Promise.all([
    queryClient.invalidateQueries({ queryKey: queryKeys.org.units(orgId) }),
    queryClient.invalidateQueries({ queryKey: ["onboarding", "rooms", orgId] }),
  ]);
  await refreshOnboardingState(orgId, m.common_action_failed());
}

async function handleCreateUnit() {
  if (!unitName.trim() && !unitNameAr.trim()) {
    toast.error(m.onboarding_step2_branch_err_name());
    return;
  }

  isSubmittingUnit = true;
  try {
    await api.createOrgUnit({
      name: unitName.trim() || unitNameAr.trim(),
      name_ar: unitNameAr.trim() || undefined,
      code: unitCode.trim() || undefined,
      unit_type: unitType,
      capacity: unitCapacity > 0 ? unitCapacity : undefined,
      is_active: true,
    });
    unitName = "";
    unitNameAr = "";
    unitCode = "";
    unitCapacity = 0;
    await invalidateStructure();
    toast.success(m.onboarding_step2_branch_created_success());
  } catch (err) {
    toast.error(extractErrorMessage(err));
  } finally {
    isSubmittingUnit = false;
  }
}

async function handleCreateRoom() {
  if (!roomName.trim() && !roomNameAr.trim()) {
    toast.error(m.onboarding_step2_room_err_name());
    return;
  }

  isSubmittingRoom = true;
  try {
    await api.createRoom({
      name: roomName.trim() || roomNameAr.trim(),
      name_ar: roomNameAr.trim() || undefined,
      room_type: roomType,
      is_exam_hall: isExamHall,
      capacity: Math.max(0, roomCapacity),
    });
    roomName = "";
    roomNameAr = "";
    roomCapacity = 30;
    isExamHall = false;
    await invalidateStructure();
    toast.success(m.onboarding_step2_room_created_success());
  } catch (err) {
    toast.error(extractErrorMessage(err));
  } finally {
    isSubmittingRoom = false;
  }
}

async function deleteUnit(unit: OrgUnitDto) {
  await api.deleteOrgUnit(String(unit.id));
  await invalidateStructure();
}

async function deleteRoom(room: RoomDto) {
  await api.deleteRoom(String(room.id));
  await invalidateStructure();
}
</script>

<div class="space-y-5">
  {#if isLoading}
    <div class="flex items-center justify-center gap-2 p-12 text-sm text-muted-foreground">
      <LoadingIndicator size={16} class="size-4 text-primary" />
      <span>{m.common_control_loading()}</span>
    </div>
  {:else}
    <!-- Section 1: Branches & Campuses -->
    <OnboardingSection
      title={m.onboarding_step2_branch_title()}
      description={m.onboarding_step2_branch_desc()}
      badge={orgUnits.length > 0 ? `${orgUnits.length}` : undefined}
      isComplete={orgUnits.length > 0}
    >
      <div class="space-y-4">
        <OnboardingPresetBar title={m.ui_copy_recommended_4917dbf2()}>
          <Button
            variant="outline"
            size="sm"
            disabled={isSubmittingUnit}
            onclick={applyBranchPreset}
            class="text-xs"
          >
            BR-{String(orgUnits.length + 1).padStart(2, "0")} · 500
          </Button>
        </OnboardingPresetBar>

        <div class="space-y-4">
          <BilingualNameFields
            arId="branch-name-ar"
            enId="branch-name-en"
            arLabel={m.onboarding_step2_branch_name_ar()}
            enLabel={m.onboarding_step2_branch_name_en()}
            bind:arValue={unitNameAr}
            bind:enValue={unitName}
            arPlaceholder={m.onboarding_step2_branch_name_ar_placeholder()}
            enPlaceholder={m.onboarding_step2_branch_name_en_placeholder()}
            kind="label"
            requestSuggestion={suggestLocalTranslation}
            replaceUneditedInitialValues
            disabled={isSubmittingUnit}
            loadingMessage={m.bilingual_entry_loading()}
            failureMessage={m.bilingual_entry_failure()}
          />

          <div class="grid gap-3 sm:grid-cols-2">
            <div class="space-y-1.5">
              <Label class="text-xs font-medium">
                {m.onboarding_step2_branch_code()}
              </Label>
              <Input
                bind:value={unitCode}
                placeholder="BR-01"
                class="font-mono text-xs"
              />
            </div>
            <div class="space-y-1.5">
              <Label class="text-xs font-medium">
                {m.onboarding_step2_branch_capacity()}
              </Label>
              <Input
                type="number"
                bind:value={unitCapacity}
                placeholder="500"
              />
            </div>
          </div>

          <div class="flex justify-end">
            <Button
              variant="default"
              size="sm"
              disabled={isSubmittingUnit || (!unitName.trim() && !unitNameAr.trim())}
              onclick={handleCreateUnit}
              class="text-xs font-semibold"
            >
              {isSubmittingUnit ? m.onboarding_step2_adding_btn() : m.onboarding_step2_add_branch_btn()}
            </Button>
          </div>
        </div>

        {#if orgUnits.length > 0}
          <div class="space-y-2 border-t border-border/50 pt-4">
            <span class="text-xs font-semibold text-muted-foreground">
              {m.onboarding_step2_configured_branches()}
            </span>
            <div class="divide-y divide-border/40 overflow-hidden rounded-md border border-border/60 bg-background">
              {#each orgUnits as unit (unit.id)}
                <div class="flex items-center justify-between gap-2 p-2.5 text-xs">
                  <div class="flex min-w-0 items-center gap-2.5">
                    <span class="flex size-7 shrink-0 items-center justify-center rounded-md bg-primary/10 text-primary">
                      <BuildingOffice size={14} />
                    </span>
                    <div class="min-w-0">
                      <div class="truncate font-medium text-foreground">
                        {unit.name_ar || unit.name}
                      </div>
                      <div class="font-mono text-[11px] text-muted-foreground">
                        {unit.code || "—"}
                      </div>
                    </div>
                  </div>
                  <div class="flex shrink-0 items-center gap-2">
                    {#if unit.capacity}
                      <Badge variant="secondary" class="text-[10px]">
                        {unit.capacity} {m.onboarding_step2_students_suffix()}
                      </Badge>
                    {/if}
                    <DeleteRecordButton label={unit.name_ar || unit.name} onDelete={() => deleteUnit(unit)} />
                  </div>
                </div>
              {/each}
            </div>
          </div>
        {/if}
      </div>
    </OnboardingSection>

    <!-- Section 2: Rooms & Venues -->
    <OnboardingSection
      title={m.onboarding_step2_room_title()}
      description={m.onboarding_step2_room_desc()}
      badge={rooms.length > 0 ? `${rooms.length}` : undefined}
      isComplete={rooms.length > 0}
    >
      <div class="space-y-4">
        <OnboardingPresetBar title={m.ui_copy_recommended_4917dbf2()}>
          <Button
            variant="outline"
            size="sm"
            disabled={isSubmittingRoom}
            onclick={applyRoomPreset}
            class="text-xs"
          >
            R-{String(rooms.length + 101).padStart(3, "0")} · {ROOM_TYPES[0].label} · 30
          </Button>
        </OnboardingPresetBar>

        <div class="space-y-4">
          <BilingualNameFields
            arId="room-name-ar"
            enId="room-name-en"
            arLabel={m.common_rooms_label_name_ar()}
            enLabel={m.common_rooms_label_name_en()}
            bind:arValue={roomNameAr}
            bind:enValue={roomName}
            arPlaceholder={m.common_rooms_placeholder_name_ar()}
            enPlaceholder={m.common_rooms_placeholder_name_en()}
            kind="label"
            requestSuggestion={suggestLocalTranslation}
            replaceUneditedInitialValues
            disabled={isSubmittingRoom}
            loadingMessage={m.bilingual_entry_loading()}
            failureMessage={m.bilingual_entry_failure()}
          />

          <div class="grid gap-3 sm:grid-cols-2">
            <div class="space-y-1.5">
              <Label class="text-xs font-medium">
                {m.onboarding_step2_room_type()}
              </Label>
              <Select type="single" bind:value={roomType}>
                <SelectTrigger class="w-full">
                  {ROOM_TYPES.find((r) => r.value === roomType)?.label || roomType}
                </SelectTrigger>
                <SelectContent>
                  {#each ROOM_TYPES as r (r.value)}
                    <SelectItem value={r.value}>{r.label}</SelectItem>
                  {/each}
                </SelectContent>
              </Select>
            </div>
            <div class="space-y-1.5">
              <Label class="text-xs font-medium">
                {m.onboarding_step2_room_capacity()}
              </Label>
              <Input
                type="number"
                bind:value={roomCapacity}
                placeholder="30"
              />
            </div>
          </div>

          <Label
            for="onboarding-room-exam-committee"
            class="flex cursor-pointer items-center gap-2.5 text-xs font-normal"
          >
            <Checkbox
              id="onboarding-room-exam-committee"
              bind:checked={isExamHall}
              disabled={isSubmittingRoom}
            />
            <span class="font-medium text-foreground">{m.common_rooms_exam_committee()}</span>
          </Label>

          <div class="flex justify-end">
            <Button
              variant="default"
              size="sm"
              disabled={isSubmittingRoom || (!roomName.trim() && !roomNameAr.trim())}
              onclick={handleCreateRoom}
              class="text-xs font-semibold"
            >
              {isSubmittingRoom ? m.onboarding_step2_adding_btn() : m.onboarding_step2_add_room_btn()}
            </Button>
          </div>
        </div>

        {#if rooms.length > 0}
          <div class="space-y-2 border-t border-border/50 pt-4">
            <span class="text-xs font-semibold text-muted-foreground">
              {m.onboarding_step2_configured_rooms()}
            </span>
            <div class="grid gap-2 sm:grid-cols-2">
              {#each rooms as room (room.id)}
                <div class="flex items-center justify-between gap-2 rounded-md border border-border/60 bg-background p-2.5 text-xs">
                  <div class="flex min-w-0 items-center gap-2">
                    <span class="flex size-6 shrink-0 items-center justify-center rounded bg-primary/10 text-primary">
                      <Pin size={12} />
                    </span>
                    <div class="min-w-0">
                      <div class="truncate font-medium text-foreground">{room.name_ar || room.name}</div>
                      <div class="text-[10px] text-muted-foreground">
                        {ROOM_TYPES.find((r) => r.value === room.room_type)?.label || room.room_type || "—"}
                      </div>
                    </div>
                  </div>
                  <div class="flex shrink-0 items-center gap-1.5">
                    <Badge variant="secondary" class="text-[10px]">
                      {room.capacity || 30} {m.onboarding_step2_seats_suffix()}
                    </Badge>
                    <DeleteRecordButton label={room.name_ar || room.name} onDelete={() => deleteRoom(room)} />
                  </div>
                </div>
              {/each}
            </div>
          </div>
        {/if}
      </div>
    </OnboardingSection>
  {/if}
</div>
