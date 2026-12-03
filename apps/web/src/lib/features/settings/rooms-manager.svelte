<!--
@component RoomsManager
Lists all rooms and venues with OrbisGrid, CRUD via RoomCreateSheet.
-->
<script lang="ts">
import { LoadingIndicator } from "@orbis/ui";
import * as m from "$lib/paraglide/messages";
import { api, extractErrorMessage, type RoomDto } from "$lib/api";
import { createRoomsQuery } from "$lib/features/academics/queries";
import { createDeleteRoomMutation, createOrgUnitsQuery } from "./queries";
import { Button } from "@orbis/ui/button";
import { Input } from "@orbis/ui/input";
import { Badge } from "@orbis/ui/badge";
import {
  Select,
  SelectTrigger,
  SelectContent,
  SelectItem,
} from "@orbis/ui/select";
import { toast } from "@orbis/ui";
import { formatDate, l } from "$lib/core/i18n";
import { getLocale } from "$lib/paraglide/runtime";
import { Plus, Search, Refresh } from "@orbis/icons";
import RoomCreateSheet from "$lib/features/academics/components/room-create-sheet.svelte";
import {
  OrbisGrid,
  selectionColumn,
  type OrbisColumnDef,
  type GridActionEvent,
  type ActionItem,
} from "@orbis/svelte-grid";
import { FilterTrigger, type UniversalFilter } from "@orbis/ui/filter-builder";
import { roomFilterFields } from "$lib/core/filter-configs";
import { confirmStore } from "$lib/stores";
import { getOrgUnitLocationPath } from "$lib/features/academics/room-location";

let { orgId }: { orgId: string } = $props();

// Queries & State
const roomsQuery = createRoomsQuery(() => orgId);
const orgUnitsQuery = createOrgUnitsQuery(() => orgId);
const deleteRoomMutation = createDeleteRoomMutation(() => orgId);

const rooms = $derived(roomsQuery.data ?? []);
const orgUnits = $derived(orgUnitsQuery.data ?? []);
const isLoading = $derived(roomsQuery.isPending || orgUnitsQuery.isPending);
const loadError = $derived(
  roomsQuery.error
    ? extractErrorMessage(roomsQuery.error)
    : orgUnitsQuery.error
      ? extractErrorMessage(orgUnitsQuery.error)
      : null,
);

let searchQuery = $state("");
let isSheetOpen = $state(false);
let sheetInitialMode = $state<"single" | "bulk">("single");
let editingRoom = $state<RoomDto | null>(null);
let selectedIds = $state<Set<string>>(new Set());
let bulkTargetOrgUnitId = $state("");
let isBulkWorking = $state(false);
let activeFilter = $state<UniversalFilter>({
  logic: "AND",
  conditions: [],
  groups: [],
});

const orgUnitsMap = $derived(new Map(orgUnits.map((u) => [String(u.id), u])));
const locationUnits = $derived(
  orgUnits.filter((unit) =>
    ["branch", "building", "facility"].includes(unit.unit_type.toLowerCase()),
  ),
);
const bulkSelectedLocationName = $derived(
  bulkTargetOrgUnitId
    ? getOrgUnitLocationPath(bulkTargetOrgUnitId, orgUnitsMap)
    : null,
);

function loadRooms() {
  return Promise.all([roomsQuery.refetch(), orgUnitsQuery.refetch()]);
}

const roomActions: ActionItem[] = [
  { id: "edit", label: m.academics_schedule_edit(), variant: "default" },
  { id: "delete", label: m.common_action_delete(), variant: "destructive" },
];

const gridSource = $derived(
  rooms.map((r, i) => {
    const locationName = r.org_unit_id
      ? getOrgUnitLocationPath(String(r.org_unit_id), orgUnitsMap) || "—"
      : "—";
    return {
      ...r,
      __selected: selectedIds.has(String(r.id)),
      __idx: i + 1,
      name: l(r.name_ar, r.name) || r.name || "—",
      building: locationName,
      floor: r.floor !== null && r.floor !== undefined ? String(r.floor) : "—",
      capacity: r.capacity ?? "—",
      room_type: r.room_type || "—",
      exam_committee: r.is_exam_hall
        ? m.common_rooms_exam_committee()
        : m.common_rooms_general_room(),
      status: "active",
      created_at_display: r.created_at
        ? formatDate(r.created_at, "datetime")
        : "—",
      updated_at_display: r.updated_at
        ? formatDate(r.updated_at, "datetime")
        : "—",
    };
  }),
);

const columns: OrbisColumnDef[] = [
  selectionColumn(),
  {
    id: "__idx",
    prop: "__idx",
    header: "#",
    name: "#",
    width: 48,
    size: 48,
    readonly: true,
    pin: "left",
    align: "center",
  },
  {
    id: "name",
    prop: "name",
    header: m.common_rooms_col_name(),
    name: m.common_rooms_col_name(),
    width: 200,
    size: 200,
    readonly: true,
    pin: "left",
    cellClass: "font-medium",
  },
  {
    id: "room_type",
    prop: "room_type",
    header: m.common_word_type(),
    name: m.common_word_type(),
    width: 130,
    size: 130,
    readonly: true,
  },
  {
    id: "exam_committee",
    prop: "exam_committee",
    header: m.common_rooms_exam_committee(),
    name: m.common_rooms_exam_committee(),
    width: 150,
    size: 150,
    readonly: true,
    type: "badge",
    align: "center",
  },
  {
    id: "building",
    prop: "building",
    header: m.common_rooms_col_location(),
    name: m.common_rooms_col_location(),
    width: 150,
    size: 150,
    readonly: true,
  },
  {
    id: "floor",
    prop: "floor",
    header: m.settings_ui_room_floor(),
    name: m.settings_ui_room_floor(),
    width: 90,
    size: 90,
    readonly: true,
    align: "center",
  },
  {
    id: "capacity",
    prop: "capacity",
    header: m.common_rooms_col_capacity(),
    name: m.common_rooms_col_capacity(),
    width: 100,
    size: 100,
    readonly: true,
    align: "center",
    type: "number",
  },
  {
    id: "status",
    prop: "status",
    header: m.common_word_status(),
    name: m.common_word_status(),
    width: 100,
    size: 100,
    type: "badge",
    align: "center",
    readonly: true,
  },
  {
    id: "created_at_display",
    prop: "created_at_display",
    header: m.ui_copy_created_at_01f6ea5f(),
    name: m.ui_copy_created_at_01f6ea5f(),
    width: 130,
    size: 130,
    readonly: true,
    cellClass: "font-mono text-xs text-muted-foreground",
  },
  {
    id: "updated_at_display",
    prop: "updated_at_display",
    header: m.ui_copy_updated_at_ba0d0a9f(),
    name: m.ui_copy_updated_at_ba0d0a9f(),
    width: 130,
    size: 130,
    readonly: true,
    cellClass: "font-mono text-xs text-muted-foreground",
  },
  {
    id: "actions",
    prop: "actions",
    header: m.ui_copy_actions_c48127a5(),
    name: m.ui_copy_actions_c48127a5(),
    width: 120,
    size: 120,
    type: "action",
    align: "center",
    readonly: true,
    meta: { items: roomActions },
  },
];

function openCreateSheet() {
  editingRoom = null;
  sheetInitialMode = "single";
  isSheetOpen = true;
}

function openBulkCreateSheet() {
  editingRoom = null;
  sheetInitialMode = "bulk";
  isSheetOpen = true;
}

async function promptDelete(room: RoomDto) {
  const confirmed = await confirmStore.prompt({
    title: m.ui_copy_delete_room_b9cc731b(),
    description: m.ui_room_delete_confirmation({
      roomName: room.name_ar || room.name,
    }),
    confirmText: m.common_action_delete(),
    variant: "destructive",
  });
  if (!confirmed) return;
  try {
    await deleteRoomMutation.mutateAsync(room.id);
    toast.success(m.ui_copy_room_deleted_successfully_6298d43a());
  } catch (err) {
    toast.error(extractErrorMessage(err));
  }
}

function handleGridAction(event: GridActionEvent) {
  if (event.actionId === "toggle-select" || event.actionId === "select") {
    const id = String(event.row?.id || "");
    if (!id) return;
    const next = new Set(selectedIds);
    if (
      event.selected === false ||
      (event.selected === undefined && next.has(id))
    ) {
      next.delete(id);
    } else {
      next.add(id);
    }
    selectedIds = next;
    return;
  }

  if (event.actionId === "select-all") {
    const next = new Set(selectedIds);
    for (const id of event.selectedIds ?? []) {
      if (event.selected) next.add(id);
      else next.delete(id);
    }
    selectedIds = next;
    return;
  }

  const room = event.row as unknown as RoomDto;
  if (!room) return;
  if (event.actionId === "dblclick" || event.actionId === "edit") {
    editingRoom = room;
    isSheetOpen = true;
  } else if (event.actionId === "delete") {
    promptDelete(room);
  }
}

async function handleBulkDelete() {
  const ids = [...selectedIds];
  if (ids.length === 0 || isBulkWorking) return;

  const confirmed = await confirmStore.prompt({
    title: m.common_rooms_bulk_delete_confirm_title(),
    description: m.common_rooms_bulk_delete_confirm_desc({ count: ids.length }),
    confirmText: m.common_action_delete(),
    variant: "destructive",
  });
  if (!confirmed) return;

  isBulkWorking = true;
  try {
    const results = await Promise.allSettled(
      ids.map((id) => deleteRoomMutation.mutateAsync(id)),
    );
    const succeeded = results.filter((r) => r.status === "fulfilled").length;
    if (succeeded > 0) {
      toast.success(m.common_rooms_bulk_deleted_success({ count: succeeded }));
      selectedIds = new Set();
      await loadRooms();
    } else {
      const rejected = results.find((r) => r.status === "rejected");
      toast.error(
        extractErrorMessage(
          rejected && rejected.status === "rejected" ? rejected.reason : null,
        ),
      );
    }
  } finally {
    isBulkWorking = false;
  }
}

async function handleBulkAssignLocation() {
  const ids = [...selectedIds];
  if (ids.length === 0 || isBulkWorking) return;

  isBulkWorking = true;
  try {
    const roomById = new Map(rooms.map((r) => [String(r.id), r]));
    const results = await Promise.allSettled(
      ids.map((id) => {
        const room = roomById.get(id);
        return api.updateRoom(id, {
          name: room?.name || room?.name_ar || id,
          name_ar: room?.name_ar || undefined,
          capacity: room?.capacity ?? 30,
          room_type: room?.room_type || "classroom",
          is_exam_hall: room?.is_exam_hall ?? false,
          floor: room?.floor ?? undefined,
          org_unit_id: bulkTargetOrgUnitId || null,
        });
      }),
    );
    const succeeded = results.filter((r) => r.status === "fulfilled").length;
    if (succeeded > 0) {
      toast.success(m.common_rooms_bulk_moved_success({ count: succeeded }));
      selectedIds = new Set();
      await loadRooms();
    } else {
      const rejected = results.find((r) => r.status === "rejected");
      toast.error(
        extractErrorMessage(
          rejected && rejected.status === "rejected" ? rejected.reason : null,
        ),
      );
    }
  } finally {
    isBulkWorking = false;
  }
}
</script>

<div class="h-full w-full overflow-y-auto p-6 flex flex-col gap-4 scrollbar-hide font-sans">
  <div class="flex items-center justify-between gap-4 flex-nowrap shrink-0">
    <div class="relative flex-1 max-w-xs">
      <Search
        size={14}
        class="absolute inset-s-2.5 top-1/2 -translate-y-1/2 text-muted-foreground pointer-events-none"
      />
      <Input
        type="text"
        placeholder={m.common_rooms_search_placeholder()}
        bind:value={searchQuery}
        class="h-8 ps-8 text-xs bg-card border-border/60"
      />
    </div>

    <div class="flex items-center gap-2">
      <FilterTrigger
        bind:filter={activeFilter}
        fields={roomFilterFields}
      />
      <Button variant="ghost" size="icon-sm" onclick={loadRooms} class="text-muted-foreground">
        {#if isLoading}<LoadingIndicator  size={14} />{:else}<Refresh size={14}   />{/if}
      </Button>
      <Button variant="outline" class="text-xs h-8 px-3 font-medium shrink-0" onclick={openBulkCreateSheet}>
        {m.common_rooms_bulk_button()}
      </Button>
      <Button variant="lime" class="text-xs h-8 px-4 font-semibold shrink-0" onclick={openCreateSheet}>
        <Plus size={14} class="me-1.5" />
        {m.common_rooms_add()}
      </Button>
    </div>
  </div>

  {#if loadError}
    <div
      role="alert"
      class="shrink-0 flex items-center justify-between gap-3 rounded-md border border-destructive/20 bg-destructive/5 px-3 py-2 text-xs text-destructive"
    >
      <span>{loadError}</span>
      <Button
        variant="ghost"
        size="sm"
        class="h-7 px-2.5 text-xs text-destructive hover:text-destructive"
        onclick={loadRooms}
      >
        {m.common_action_retry()}
      </Button>
    </div>
  {/if}

  {#if selectedIds.size > 0}
    <div
      class="shrink-0 flex flex-wrap items-center justify-between gap-3 rounded-md border border-border/60 bg-card px-3 py-2"
    >
      <div class="flex items-center gap-2">
        <Badge variant="secondary" class="font-mono text-xs">
          {selectedIds.size}
        </Badge>
        <Button
          variant="ghost"
          size="sm"
          class="h-7 px-2 text-xs text-muted-foreground"
          disabled={isBulkWorking}
          onclick={() => (selectedIds = new Set())}
        >
          {m.common_rooms_bulk_clear_selection()}
        </Button>
      </div>

      <div class="flex flex-wrap items-center gap-2">
        <Select
          type="single"
          value={bulkTargetOrgUnitId || "unassigned"}
          onValueChange={(value) =>
            (bulkTargetOrgUnitId = value === "unassigned" ? "" : value ?? "")
          }
          disabled={isBulkWorking}
        >
          <SelectTrigger class="h-8 text-xs min-w-44 bg-background">
            {bulkSelectedLocationName || m.common_org_unit_none()}
          </SelectTrigger>
          <SelectContent>
            <SelectItem value="unassigned">{m.common_org_unit_none()}</SelectItem>
            {#each locationUnits as unit (unit.id)}
              <SelectItem value={String(unit.id)}>
                {getOrgUnitLocationPath(String(unit.id), orgUnitsMap) || unit.name}
              </SelectItem>
            {/each}
          </SelectContent>
        </Select>

        <Button
          variant="outline"
          size="sm"
          class="h-8 px-3 text-xs"
          disabled={isBulkWorking}
          onclick={handleBulkAssignLocation}
        >
          {m.common_rooms_bulk_move_branch()}
        </Button>

        <Button
          variant="destructive"
          size="sm"
          class="h-8 px-3 text-xs"
          disabled={isBulkWorking}
          onclick={handleBulkDelete}
        >
          {m.common_rooms_bulk_delete()}
        </Button>
      </div>
    </div>
  {/if}

  <div class="flex-1 min-h-0">
    <OrbisGrid
      {columns}
      source={gridSource}
      loading={isLoading}
      clientQuery
      toolbar={false}
      search={searchQuery}
      filter={activeFilter}
      emptyTitle={m.common_rooms_empty()}
      emptyDescription={m.common_rooms_empty_desc()}
      rtl={getLocale() === "ar"}
      readonly
      onaction={handleGridAction}
    />
  </div>
</div>

<RoomCreateSheet
  bind:open={isSheetOpen}
  {orgId}
  room={editingRoom}
  initialMode={sheetInitialMode}
  onSuccess={loadRooms}
/>
