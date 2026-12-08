<script lang="ts">
import * as m from "$lib/paraglide/messages";
import { Badge } from "@orbis/ui/badge";
import { Switch } from "@orbis/ui/switch";
import EmptyState from "$lib/shared/components/empty-state.svelte";

interface RoomRow {
  id: string;
  name: string;
  capacity: number;
  assigned: number;
  remaining: number;
  is_exam_hall: boolean;
}

let {
  rows,
  activeCount,
  totalCapacity,
  candidatesCount,
  canManageRooms,
  togglingRoomIds,
  onToggleHall,
}: {
  rows: RoomRow[];
  activeCount: number;
  totalCapacity: number;
  candidatesCount: number;
  canManageRooms: boolean;
  togglingRoomIds: Set<string>;
  onToggleHall: (roomId: string, checked: boolean) => void;
} = $props();
</script>

<section class="flex min-h-0 flex-1 flex-col gap-3 overflow-hidden">
  <div class="flex shrink-0 flex-wrap items-center justify-between gap-2">
    <div class="flex items-center gap-2">
      <h2 class="text-sm font-medium text-foreground">
        {m.common_exams_stat_halls()}
      </h2>
      <Badge variant="outline" class="tabular-nums">
        {activeCount} / {rows.length}
      </Badge>
    </div>
    <div class="flex items-center gap-3 text-xs text-muted-foreground tabular-nums">
      <span>{m.common_org_unit_capacity()}: {totalCapacity}</span>
      <span>·</span>
      <span>{m.exams_seating_candidates_title()}: {candidatesCount}</span>
    </div>
  </div>

  <div class="min-h-0 flex-1 overflow-y-auto rounded-md border border-border/80 bg-card">
    {#if rows.length === 0}
      <EmptyState
        title={m.common_dt_empty()}
        description={m.common_exams_stat_halls()}
      />
    {:else}
      <table class="w-full text-start text-sm">
        <thead class="sticky top-0 z-10 border-b border-border/60 bg-muted/40 text-xs text-muted-foreground">
          <tr>
            <th class="px-4 py-2.5 text-start font-medium">{m.exams_col_room()}</th>
            <th class="px-4 py-2.5 text-center font-medium">{m.common_org_unit_capacity()}</th>
            <th class="px-4 py-2.5 text-center font-medium">{m.common_exams_detail_seating()}</th>
            <th class="px-4 py-2.5 text-center font-medium">{m.academic_calendar_remaining()}</th>
            <th class="px-4 py-2.5 text-center font-medium">{m.common_exams_stat_halls()}</th>
          </tr>
        </thead>
        <tbody class="divide-y divide-border/50">
          {#each rows as room (room.id)}
            <tr class="transition-colors hover:bg-muted/20">
              <td class="px-4 py-2.5 font-medium text-foreground">{room.name}</td>
              <td class="px-4 py-2.5 text-center tabular-nums text-muted-foreground">{room.capacity}</td>
              <td class="px-4 py-2.5 text-center tabular-nums text-muted-foreground">{room.assigned}</td>
              <td class="px-4 py-2.5 text-center tabular-nums text-muted-foreground">{room.remaining}</td>
              <td class="px-4 py-2.5 text-center">
                <div class="inline-flex items-center justify-center">
                  <Switch
                    checked={room.is_exam_hall}
                    disabled={!canManageRooms || togglingRoomIds.has(room.id)}
                    aria-label={`${m.common_exams_stat_halls()} — ${room.name}`}
                    onCheckedChange={(checked) => onToggleHall(room.id, checked)}
                  />
                </div>
              </td>
            </tr>
          {/each}
        </tbody>
      </table>
    {/if}
  </div>
</section>
