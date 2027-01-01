<script lang="ts">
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
import { useMinistryOffice } from "#lib/features/ministry/office-state.svelte";
import type { School } from "#lib/types";

const office = useMinistryOffice();
let sheetOpen = $state(false);
let editingSchool = $state<School | null>(null);
let schoolCode = $state("");
let schoolNameAr = $state("");
let schoolNameEn = $state("");
let searchQuery = $state("");
let isSubmitting = $state(false);

const gridActions = $derived<ActionItem[]>([
  { id: "copy", label: m.ministry_copy() },
  ...(authStore.canManageSchools
    ? [
        { id: "edit", label: m.common_action_edit() },
        { id: "rotate", label: m.ministry_schools_rotate_secret() },
      ]
    : []),
]);

const columns = $derived<OrbisColumnDef[]>([
  {
    id: "school_code",
    prop: "school_code",
    header: m.ministry_school_code_label(),
    name: "Code",
    width: 150,
    readonly: true,
    cellClass: "font-mono font-semibold text-foreground",
  },
  {
    id: "name_ar",
    prop: "name_ar",
    header: m.ministry_col_school(),
    name: "School",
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
    type: "action",
    align: "center",
    readonly: true,
    meta: { items: gridActions },
  },
]);

const gridRows = $derived(
  office.schools.map((s) => ({
    ...s,
    last_sync_display: s.last_sync_at ?? m.ministry_never_synced(),
  })),
);

function openCreate() {
  editingSchool = null;
  schoolCode = "";
  schoolNameAr = "";
  schoolNameEn = "";
  sheetOpen = true;
}

function openEdit(school: School) {
  editingSchool = school;
  schoolCode = school.school_code;
  schoolNameAr = school.name_ar;
  schoolNameEn = school.name;
  sheetOpen = true;
}

async function handleGridAction(event: GridActionEvent) {
  const school = office.schools.find((s) => s.id === event.row?.id);
  if (!school) return;

  if (event.actionId === "copy") {
    office.copyText(school.sync_secret);
  } else if (
    (event.actionId === "edit" || event.actionId === "dblclick") &&
    authStore.canManageSchools
  ) {
    openEdit(school);
  } else if (event.actionId === "rotate" && authStore.canManageSchools) {
    try {
      await ministryApi.rotateSchoolSecret(school.id);
      toast.success(m.ministry_schools_rotated_toast());
      await office.loadAll();
    } catch (err) {
      toast.error(err instanceof Error ? err.message : String(err));
    }
  }
}

async function handleSubmit(event: SubmitEvent) {
  event.preventDefault();
  if (!schoolCode.trim() || !schoolNameAr.trim()) return;
  isSubmitting = true;
  try {
    if (editingSchool) {
      await ministryApi.updateSchool(editingSchool.id, {
        name_ar: schoolNameAr.trim(),
        name: schoolNameEn.trim() || schoolNameAr.trim(),
        status: editingSchool.status,
      });
      await office.loadAll();
      toast.success(m.common_grades_save_success());
      sheetOpen = false;
    } else {
      const ok = await office.registerSchool(
        schoolCode.trim(),
        schoolNameAr.trim(),
      );
      if (ok) {
        sheetOpen = false;
      }
    }
  } catch (err) {
    toast.error(err instanceof Error ? err.message : String(err));
  } finally {
    isSubmitting = false;
  }
}
</script>

<div class="flex h-full w-full flex-col gap-4 overflow-hidden p-4 sm:p-6">
  <div class="flex flex-wrap items-center justify-between gap-3 shrink-0">
    <h1 class="text-xl font-semibold text-foreground">{m.ministry_schools_title()}</h1>
    <div class="flex items-center gap-2">
      <div class="relative w-64">
        <Search class="pointer-events-none absolute top-1/2 size-3.5 -translate-y-1/2 text-muted-foreground ltr:left-2.5 rtl:right-2.5" />
        <Input
          bind:value={searchQuery}
          placeholder={m.ministry_search_schools_placeholder()}
          class="h-9 text-xs ltr:pl-8 rtl:pr-8"
        />
      </div>
      {#if authStore.canManageSchools}
        <Button variant="lime" size="sm" onclick={openCreate}>
          <Plus size={14} />
          {m.ministry_register_school_btn()}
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
      <SheetTitle>
        {editingSchool ? m.common_action_edit() : m.ministry_register_school_btn()}
      </SheetTitle>
    </SheetHeader>
    <form onsubmit={handleSubmit} class="flex flex-1 flex-col justify-between overflow-y-auto p-6">
      <div class="space-y-4">
        <FormField id="reg-school-code" label={m.ministry_school_code_label()} required>
          {#snippet children()}
            <Input
              id="reg-school-code"
              bind:value={schoolCode}
              dir="ltr"
              required
              disabled={!!editingSchool}
              placeholder="SCH-YE-001"
              class="h-9 font-mono text-xs"
            />
          {/snippet}
        </FormField>

        <BilingualNameFields
          arId="reg-school-name-ar"
          enId="reg-school-name-en"
          arLabel={m.ministry_school_name_label()}
          enLabel={m.ministry_auth_full_name_en()}
          bind:arValue={schoolNameAr}
          bind:enValue={schoolNameEn}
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
          {editingSchool ? m.common_action_save() : m.ministry_register_school_btn()}
        </Button>
      </div>
    </form>
  </SheetContent>
</Sheet>
