<!--
@component RoomCreateSheet
A slide-over Sheet component for creating (single or bulk) or editing a room.
Uses the shared @orbis/ui/sheet component.
-->
<script lang="ts">
import { Sheet, SheetContent, SheetHeader, SheetTitle } from "@orbis/ui/sheet";
import { Tabs, TabsList, TabsTrigger } from "@orbis/ui/tabs";
import RoomForm from "./room-form.svelte";
import RoomBulkForm from "./room-bulk-form.svelte";
import * as m from "$lib/paraglide/messages";

type CreateMode = "single" | "bulk";

let {
  open = $bindable(false),
  orgId,
  room = null,
  initialMode = "single",
  defaultOrgUnitId = "",
  onSuccess,
}: {
  open: boolean;
  orgId: string;
  room?: any;
  initialMode?: CreateMode;
  defaultOrgUnitId?: string;
  onSuccess: () => void;
} = $props();

const isEdit = $derived(!!room);
let mode = $state<CreateMode>("single");

$effect(() => {
  if (open) {
    mode = isEdit ? "single" : initialMode;
  }
});

const activeMode = $derived(isEdit ? "single" : mode);
</script>

<Sheet bind:open>
  <SheetContent
    contentClass={activeMode === "bulk"
      ? "data-[side=end]:sm:!max-w-2xl"
      : "data-[side=end]:sm:!max-w-xl"}
    class="flex flex-col h-full overflow-hidden p-0 gap-0"
  >
    {#if isEdit}
      <RoomForm
        {orgId}
        {room}
        {defaultOrgUnitId}
        onSuccess={() => {
          open = false;
          onSuccess();
        }}
        onCancel={() => (open = false)}
      />
    {:else}
      <SheetHeader
        class="text-start select-none px-6 py-4 border-b border-border/40 shrink-0 flex flex-col gap-3"
      >
        <SheetTitle class="text-xl font-bold text-foreground pe-8">
          {activeMode === "bulk"
            ? m.common_rooms_bulk_title()
            : m.common_rooms_add()}
        </SheetTitle>

        <Tabs
          value={activeMode}
          onValueChange={(value) => {
            if (value === "single" || value === "bulk") {
              mode = value;
            }
          }}
        >
          <TabsList class="grid w-full grid-cols-2">
            <TabsTrigger value="single">
              {m.common_rooms_bulk_mode_single()}
            </TabsTrigger>
            <TabsTrigger value="bulk">
              {m.common_rooms_bulk_mode_bulk()}
            </TabsTrigger>
          </TabsList>
        </Tabs>
      </SheetHeader>

      <div class="flex-1 min-h-0 overflow-hidden">
        {#if activeMode === "bulk"}
          <RoomBulkForm
            {orgId}
            {defaultOrgUnitId}
            showHeader={false}
            onSuccess={() => {
              open = false;
              onSuccess();
            }}
            onCancel={() => (open = false)}
          />
        {:else}
          <RoomForm
            {orgId}
            {defaultOrgUnitId}
            showHeader={false}
            onSuccess={() => {
              open = false;
              onSuccess();
            }}
            onCancel={() => (open = false)}
          />
        {/if}
      </div>
    {/if}
  </SheetContent>
</Sheet>
