<script lang="ts">
import { onMount } from "svelte";
import { Button } from "@orbis/ui/button";
import { Input } from "@orbis/ui/input";
import { FormField, toast } from "@orbis/ui";
import { BilingualNameFields } from "@orbis/ui/bilingual-name-fields";
import { Sheet, SheetContent, SheetHeader, SheetTitle } from "@orbis/ui/sheet";
import {
  OrbisGrid,
  type ActionItem,
  type GridActionEvent,
  type OrbisColumnDef,
} from "@orbis/svelte-grid";
import { Plus, Search } from "@orbis/icons";
import * as m from "#lib/paraglide/messages";
import { getLocale } from "#lib/paraglide/runtime";
import { ministryApi } from "#lib/api/ministry";
import { authStore } from "#lib/stores/auth.svelte";
import { suggestLocalTranslation } from "#lib/shared/translation/local-engine";
import type { RegisteredOffice } from "#lib/types";

let offices = $state<RegisteredOffice[]>([]);
let loading = $state(true);
let sheetOpen = $state(false);
let officeCode = $state("");
let officeNameAr = $state("");
let officeNameEn = $state("");
let searchQuery = $state("");
let isSubmitting = $state(false);

async function loadOffices() {
  loading = true;
  try {
    offices = await ministryApi.listOffices();
  } catch (err) {
    toast.error(err instanceof Error ? err.message : String(err));
  } finally {
    loading = false;
  }
}

onMount(() => {
  void loadOffices();
});

const gridActions = $derived<ActionItem[]>([
  { id: "copy", label: m.ministry_copy() },
  ...(authStore.canManageSchools
    ? [{ id: "rotate", label: m.ministry_schools_rotate_secret() }]
    : []),
]);

const columns = $derived<OrbisColumnDef[]>([
  {
    id: "office_code",
    prop: "office_code",
    header: m.ministry_office_code_label(),
    name: "Code",
    width: 150,
    readonly: true,
    cellClass: "font-mono font-semibold text-foreground",
  },
  {
    id: "name_ar",
    prop: "name_ar",
    header: m.ministry_col_office(),
    name: "Office",
    width: 240,
    readonly: true,
  },
  {
    id: "sync_secret",
    prop: "sync_secret",
    header: m.ministry_sync_secret_col(),
    name: "Secret",
    width: 260,
    readonly: true,
    cellClass: "font-mono text-xs text-muted-foreground",
  },
  {
    id: "last_sync_display",
    prop: "last_sync_display",
    header: m.ministry_last_sync_col(),
    name: "Last Sync",
    width: 160,
    readonly: true,
  },
  {
    id: "actions",
    prop: "actions",
    header: "",
    name: "Actions",
    width: 140,
    readonly: true,
    type: "action",
    align: "center",
    meta: { items: gridActions },
  },
]);

const gridRows = $derived(
  offices.map((o) => ({
    ...o,
    last_sync_display: o.last_sync_at ? o.last_sync_at.slice(0, 10) : "—",
  })),
);

function openCreate() {
  officeCode = "";
  officeNameAr = "";
  officeNameEn = "";
  sheetOpen = true;
}

async function handleSubmit(e: Event) {
  e.preventDefault();
  if (!officeCode.trim() || !officeNameAr.trim() || isSubmitting) return;
  isSubmitting = true;
  try {
    await ministryApi.registerOffice({
      office_code: officeCode.trim(),
      name_ar: officeNameAr.trim(),
      name: officeNameEn.trim() || officeNameAr.trim(),
    });
    sheetOpen = false;
    await loadOffices();
    toast.success(m.ministry_settings_saved_toast());
  } catch (err) {
    toast.error(err instanceof Error ? err.message : String(err));
  } finally {
    isSubmitting = false;
  }
}

async function handleGridAction(e: GridActionEvent) {
  const row = e.row as unknown as RegisteredOffice;
  if (e.actionId === "copy") {
    await navigator.clipboard.writeText(row.sync_secret);
    toast.success(m.ministry_copied_toast());
  } else if (e.actionId === "rotate") {
    try {
      await ministryApi.rotateOfficeSecret(row.id);
      await loadOffices();
      toast.success(m.ministry_schools_rotated_toast());
    } catch (err) {
      toast.error(err instanceof Error ? err.message : String(err));
    }
  }
}
</script>

<svelte:head>
  <title>{m.ministry_nav_offices()} | {m.ministry_app_name()}</title>
</svelte:head>

<div class="flex h-full flex-col overflow-hidden p-4 sm:p-6 gap-4">
  <div class="flex flex-wrap items-center justify-between gap-2 shrink-0">
    <div class="flex items-center gap-2 ms-auto">
      <div class="relative w-64">
        <Search size={14} class="pointer-events-none absolute start-2.5 top-1/2 -translate-y-1/2 text-muted-foreground" />
        <Input
          bind:value={searchQuery}
          placeholder={m.ministry_search_placeholder()}
          class="h-8 ps-8 text-xs"
        />
      </div>
      {#if authStore.canManageSchools}
        <Button variant="lime" size="sm" onclick={openCreate}>
          <Plus size={14} />
          {m.ministry_register_office_btn()}
        </Button>
      {/if}
    </div>
  </div>

  <div class="min-h-0 flex-1 w-full overflow-hidden">
    <OrbisGrid
      source={gridRows}
      {columns}
      toolbar={false}
      clientQuery
      search={searchQuery}
      rtl={getLocale() === "ar"}
      readonly
      {loading}
      onaction={handleGridAction}
    />
  </div>
</div>

<Sheet bind:open={sheetOpen}>
  <SheetContent
    contentClass="data-[side=end]:sm:!max-w-xl"
    class="flex flex-col h-full overflow-hidden p-0 gap-0"
  >
    <SheetHeader class="border-b border-border px-6 py-4">
      <SheetTitle>{m.ministry_register_office_btn()}</SheetTitle>
    </SheetHeader>
    <form onsubmit={handleSubmit} class="flex flex-1 flex-col justify-between overflow-y-auto p-6">
      <div class="space-y-4">
        <FormField id="reg-office-code" label={m.ministry_office_code_label()} required>
          {#snippet children()}
            <Input
              id="reg-office-code"
              bind:value={officeCode}
              dir="ltr"
              required
              placeholder="OFF-IBB-01"
              class="h-9 font-mono text-xs"
            />
          {/snippet}
        </FormField>

        <BilingualNameFields
          arId="reg-office-name-ar"
          enId="reg-office-name-en"
          arLabel={m.ministry_office_name_ar()}
          enLabel={m.ministry_office_name_en()}
          bind:arValue={officeNameAr}
          bind:enValue={officeNameEn}
          kind="label"
          arRequired={true}
          requestSuggestion={suggestLocalTranslation}
          disabled={isSubmitting}
          loadingMessage={m.bilingual_entry_loading()}
          failureMessage={m.bilingual_entry_failure()}
        />
      </div>

      <div class="flex justify-end gap-2 border-t border-border pt-4 mt-6">
        <Button type="button" variant="outline" size="sm" onclick={() => (sheetOpen = false)}>
          {m.common_action_cancel()}
        </Button>
        <Button type="submit" variant="lime" size="sm" disabled={isSubmitting}>
          {m.ministry_register_office_btn()}
        </Button>
      </div>
    </form>
  </SheetContent>
</Sheet>
