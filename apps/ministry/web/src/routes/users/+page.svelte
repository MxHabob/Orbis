<script lang="ts">
import { onMount } from "svelte";
import * as m from "#lib/paraglide/messages";
import { getLocale } from "#lib/paraglide/runtime";
import { ministryApi } from "#lib/api/ministry";
import type { MinistryRole, MinistryUser } from "#lib/types";
import { suggestLocalTranslation } from "#lib/shared/translation/local-engine";
import { FormField, toast } from "@orbis/ui";
import { BilingualNameFields } from "@orbis/ui/bilingual-name-fields";
import { Button } from "@orbis/ui/button";
import { Input } from "@orbis/ui/input";
import {
  Select,
  SelectContent,
  SelectItem,
  SelectTrigger,
} from "@orbis/ui/select";
import { Sheet, SheetContent, SheetHeader, SheetTitle } from "@orbis/ui/sheet";
import {
  OrbisGrid,
  type ActionItem,
  type GridActionEvent,
  type OrbisColumnDef,
} from "@orbis/svelte-grid";
import { Plus } from "@orbis/icons";

let sheetOpen = $state(false);
let editingUser = $state<MinistryUser | null>(null);
let users = $state<MinistryUser[]>([]);
let username = $state("");
let password = $state("");
let fullNameAr = $state("");
let fullNameEn = $state("");
let role = $state<MinistryRole>("control_reviewer");
let isActive = $state(true);
let submitting = $state(false);

function roleLabel(r: string): string {
  if (r === "office_director") return m.ministry_role_office_director();
  if (r === "control_reviewer") return m.ministry_role_control_reviewer();
  if (r === "sync_officer") return m.ministry_role_sync_officer();
  return m.ministry_role_auditor();
}

const gridActions = $derived<ActionItem[]>([
  { id: "edit", label: m.common_action_edit() },
  { id: "toggle", label: m.ministry_users_updated_toast() },
]);

const columns = $derived<OrbisColumnDef[]>([
  {
    id: "username",
    prop: "username",
    header: m.ministry_auth_identifier(),
    name: "Username",
    width: 200,
    readonly: true,
    cellClass: "font-mono font-semibold text-foreground",
  },
  {
    id: "full_name_ar",
    prop: "full_name_ar",
    header: m.ministry_auth_full_name_ar(),
    name: "Name",
    width: 240,
    readonly: true,
  },
  {
    id: "roleDisplay",
    prop: "roleDisplay",
    header: m.ministry_users_role_label(),
    name: "Role",
    width: 170,
    readonly: true,
  },
  {
    id: "statusDisplay",
    prop: "statusDisplay",
    header: m.ministry_col_status(),
    name: "Status",
    width: 120,
    type: "badge",
    align: "center",
    readonly: true,
  },
  {
    id: "actions",
    prop: "actions",
    header: "",
    name: "Actions",
    width: 120,
    type: "action",
    align: "center",
    readonly: true,
    meta: { items: gridActions },
  },
]);

const gridRows = $derived(
  users.map((u) => ({
    ...u,
    roleDisplay: roleLabel(u.role),
    statusDisplay: u.is_active
      ? m.ministry_users_active()
      : m.ministry_users_disabled(),
  })),
);

function openCreate() {
  editingUser = null;
  username = "";
  password = "";
  fullNameAr = "";
  fullNameEn = "";
  role = "control_reviewer";
  isActive = true;
  sheetOpen = true;
}

function openEdit(user: MinistryUser) {
  editingUser = user;
  username = user.username;
  password = "";
  fullNameAr = user.full_name_ar;
  fullNameEn = user.full_name_en;
  role = user.role;
  isActive = user.is_active;
  sheetOpen = true;
}

async function loadUsers() {
  try {
    users = await ministryApi.listUsers();
  } catch (err) {
    toast.error(err instanceof Error ? err.message : String(err));
  }
}

async function handleSubmit(event: SubmitEvent) {
  event.preventDefault();
  submitting = true;
  try {
    if (editingUser) {
      await ministryApi.updateUser(
        editingUser.id,
        role,
        isActive,
        fullNameAr.trim(),
        fullNameEn.trim() || fullNameAr.trim(),
      );
      toast.success(m.ministry_users_updated_toast());
    } else {
      await ministryApi.createUser({
        username,
        password,
        full_name_ar: fullNameAr,
        full_name_en: fullNameEn || fullNameAr,
        role,
      });
      toast.success(m.ministry_users_created_toast());
    }
    sheetOpen = false;
    await loadUsers();
  } catch (err) {
    toast.error(err instanceof Error ? err.message : String(err));
  } finally {
    submitting = false;
  }
}

async function handleGridAction(event: GridActionEvent) {
  const user = users.find((u) => u.id === event.row?.id);
  if (!user) return;
  if (event.actionId === "edit" || event.actionId === "dblclick") {
    openEdit(user);
    return;
  }
  if (event.actionId === "toggle") {
    try {
      await ministryApi.updateUser(user.id, user.role, !user.is_active);
      toast.success(m.ministry_users_updated_toast());
      await loadUsers();
    } catch (err) {
      toast.error(err instanceof Error ? err.message : String(err));
    }
  }
}

onMount(() => {
  void loadUsers();
});
</script>

<div class="flex h-full w-full flex-col gap-4 overflow-hidden p-4 sm:p-6">
  <div class="flex flex-wrap items-center justify-between gap-3 shrink-0">
    <h1 class="text-xl font-semibold text-foreground">
      {m.ministry_users_title()}
    </h1>
    <Button variant="lime" size="sm" onclick={openCreate}>
      <Plus size={14} />
      {m.ministry_users_add_btn()}
    </Button>
  </div>

  <div class="min-h-0 flex-1 w-full overflow-hidden">
    <OrbisGrid
      source={gridRows}
      {columns}
      toolbar={false}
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
        {editingUser ? m.common_action_edit() : m.ministry_users_add_btn()}
      </SheetTitle>
    </SheetHeader>
    <form onsubmit={handleSubmit} class="flex flex-1 flex-col justify-between overflow-y-auto p-6">
      <div class="space-y-4">
        <BilingualNameFields
          arId="u-name-ar"
          enId="u-name-en"
          arLabel={m.ministry_auth_full_name_ar()}
          enLabel={m.ministry_auth_full_name_en()}
          bind:arValue={fullNameAr}
          bind:enValue={fullNameEn}
          kind="label"
          arRequired={true}
          requestSuggestion={suggestLocalTranslation}
          disabled={submitting}
          loadingMessage={m.bilingual_entry_loading()}
          failureMessage={m.bilingual_entry_failure()}
        />

        <FormField id="u-username" label={m.ministry_auth_identifier()} required>
          {#snippet children()}
            <Input id="u-username" bind:value={username} dir="ltr" required disabled={!!editingUser} class="h-9 text-xs" />
          {/snippet}
        </FormField>

        {#if !editingUser}
          <FormField id="u-password" label={m.ministry_auth_password()} required>
            {#snippet children()}
              <Input id="u-password" type="password" bind:value={password} required class="h-9 text-xs" />
            {/snippet}
          </FormField>
        {/if}

        <FormField id="u-role" label={m.ministry_users_role_label()}>
          {#snippet children()}
            <Select
              type="single"
              value={role}
              onValueChange={(v) => {
                if (v) role = v as MinistryRole;
              }}
            >
              <SelectTrigger id="u-role" class="h-9 w-full text-xs">
                {roleLabel(role)}
              </SelectTrigger>
              <SelectContent>
                <SelectItem value="office_director">{m.ministry_role_office_director()}</SelectItem>
                <SelectItem value="control_reviewer">{m.ministry_role_control_reviewer()}</SelectItem>
                <SelectItem value="sync_officer">{m.ministry_role_sync_officer()}</SelectItem>
                <SelectItem value="auditor">{m.ministry_role_auditor()}</SelectItem>
              </SelectContent>
            </Select>
          {/snippet}
        </FormField>
      </div>

      <div class="flex justify-end gap-2 border-t border-border pt-4 mt-6">
        <Button type="button" variant="outline" size="sm" onclick={() => (sheetOpen = false)}>
          {m.common_action_cancel()}
        </Button>
        <Button type="submit" variant="lime" size="sm" disabled={submitting}>
          {editingUser ? m.common_action_save() : m.ministry_users_add_btn()}
        </Button>
      </div>
    </form>
  </SheetContent>
</Sheet>
