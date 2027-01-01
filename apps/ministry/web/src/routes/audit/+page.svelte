<script lang="ts">
import { onMount } from "svelte";
import * as m from "#lib/paraglide/messages";
import { getLocale } from "#lib/paraglide/runtime";
import { formatDate } from "#lib/core/i18n";
import { ministryApi } from "#lib/api/ministry";
import type { AuditLogEntry } from "#lib/types";
import { toast } from "@orbis/ui";
import { OrbisGrid, type OrbisColumnDef } from "@orbis/svelte-grid";

let logs = $state<AuditLogEntry[]>([]);

const columns: OrbisColumnDef[] = [
  {
    id: "username",
    prop: "username",
    header: m.ministry_audit_actor(),
    name: "Actor",
    width: 160,
    readonly: true,
    cellClass: "font-mono font-semibold text-foreground",
  },
  {
    id: "action",
    prop: "action",
    header: m.ministry_audit_action(),
    name: "Action",
    width: 220,
    readonly: true,
    cellClass: "font-mono text-primary",
  },
  {
    id: "targetDisplay",
    prop: "targetDisplay",
    header: m.ministry_audit_target(),
    name: "Target",
    width: 260,
    readonly: true,
    cellClass: "font-mono text-muted-foreground",
  },
  {
    id: "timeDisplay",
    prop: "timeDisplay",
    header: m.ministry_audit_time(),
    name: "Time",
    width: 180,
    readonly: true,
    cellClass: "tabular-nums text-muted-foreground",
  },
];

const gridRows = $derived(
  logs.map((l) => ({
    ...l,
    targetDisplay: `${l.target_type}: ${l.target_id}`,
    timeDisplay: formatDate(l.created_at, "datetime"),
  })),
);

onMount(async () => {
  try {
    logs = await ministryApi.listAuditLogs();
  } catch (err) {
    toast.error(err instanceof Error ? err.message : String(err));
  }
});
</script>

<div class="flex h-full w-full flex-col gap-4 overflow-hidden p-4 sm:p-6">
  <h1 class="shrink-0 text-xl font-semibold text-foreground">
    {m.ministry_audit_title()}
  </h1>

  <div class="min-h-0 flex-1 w-full overflow-hidden">
    <OrbisGrid
      source={gridRows}
      {columns}
      toolbar={false}
      rtl={getLocale() === "ar"}
      readonly
    />
  </div>
</div>
