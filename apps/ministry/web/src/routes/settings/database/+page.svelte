<script lang="ts">
import * as m from "#lib/paraglide/messages";
import { localizeHref } from "#lib/paraglide/runtime";
import { toast } from "@orbis/ui";
import { Button } from "@orbis/ui/button";
import { Card, CardContent, CardHeader, CardTitle } from "@orbis/ui/card";
import {
  AlertDialog,
  AlertDialogAction,
  AlertDialogCancel,
  AlertDialogContent,
  AlertDialogDescription,
  AlertDialogFooter,
  AlertDialogHeader,
  AlertDialogTitle,
} from "@orbis/ui/alert-dialog";
import SettingsRow from "#lib/shared/components/settings-row.svelte";
import {
  getApiBaseUrl,
  getConnectionMode,
  ministryApi,
} from "#lib/api/ministry";
import { downloadsStore } from "#lib/stores/downloads.svelte";
import { useMinistryOffice } from "#lib/features/ministry/office-state.svelte";

const office = useMinistryOffice();
let pendingRestoreData = $state<Record<string, unknown> | null>(null);
let backingUp = $state(false);
let restoring = $state(false);

async function handleDownloadBackup() {
  backingUp = true;
  try {
    const snapshot = await ministryApi.exportBackup();
    const jsonStr = JSON.stringify(snapshot, null, 2);
    const bytes = new TextEncoder().encode(jsonStr);
    const bin = Array.from(bytes, (b) => String.fromCharCode(b)).join("");
    const fileName = `ministry-backup-${new Date().toISOString().slice(0, 10)}.json`;
    await downloadsStore.saveBase64File(fileName, btoa(bin), "bundle");
    toast.success(m.ministry_backup_created_toast());
  } catch (err) {
    toast.error(err instanceof Error ? err.message : String(err));
  } finally {
    backingUp = false;
  }
}

function handlePickRestoreFile() {
  const input = document.createElement("input");
  input.type = "file";
  input.accept = ".json";
  input.onchange = async () => {
    const file = input.files?.[0];
    if (!file) return;
    try {
      const parsed = JSON.parse(await file.text()) as Record<string, unknown>;
      pendingRestoreData = parsed;
    } catch (err) {
      toast.error(err instanceof Error ? err.message : String(err));
    }
  };
  input.click();
}

async function confirmRestore() {
  if (!pendingRestoreData) return;
  const data = pendingRestoreData;
  pendingRestoreData = null;
  restoring = true;
  try {
    await ministryApi.restoreBackup(data);
    await office.loadAll();
    toast.success(m.ministry_backup_restored_toast());
  } catch (err) {
    toast.error(err instanceof Error ? err.message : String(err));
  } finally {
    restoring = false;
  }
}
</script>

<div class="h-full w-full overflow-y-auto scrollbar-hide bg-background">
  <div class="flex w-full flex-col gap-6 p-4 sm:p-6">
    <h1 class="text-xl font-semibold text-foreground">
      {m.settings_nav_database()}
    </h1>

    <Card>
      <CardHeader class="border-b border-border/60">
        <CardTitle class="text-base">{m.settings_connection_settings()}</CardTitle>
      </CardHeader>
      <CardContent class="p-0">
        <SettingsRow
          title={m.setup_connection_page_title()}
          description={getConnectionMode() === "local" ? m.ministry_connection_mode_local() : getApiBaseUrl()}
          last
        >
          {#snippet children()}
            <Button variant="outline" size="sm" href={localizeHref("/connection")}>
              {m.settings_connection_settings()}
            </Button>
          {/snippet}
        </SettingsRow>
      </CardContent>
    </Card>

    <Card>
      <CardHeader class="border-b border-border/60">
        <CardTitle class="text-base">{m.ministry_backup_section()}</CardTitle>
      </CardHeader>
      <CardContent class="p-0">
        <SettingsRow title={m.ministry_backup_section()} last>
          {#snippet children()}
            <div class="flex flex-wrap gap-2">
              <Button type="button" variant="outline" size="sm" disabled={backingUp} onclick={handleDownloadBackup}>
                {m.ministry_backup_download_btn()}
              </Button>
              <Button type="button" variant="outline" size="sm" disabled={restoring} onclick={handlePickRestoreFile}>
                {m.ministry_backup_restore_btn()}
              </Button>
            </div>
          {/snippet}
        </SettingsRow>
      </CardContent>
    </Card>
  </div>
</div>

<AlertDialog
  open={pendingRestoreData !== null}
  onOpenChange={(open) => {
    if (!open) pendingRestoreData = null;
  }}
>
  <AlertDialogContent>
    <AlertDialogHeader>
      <AlertDialogTitle>{m.ministry_backup_restore_confirm_title()}</AlertDialogTitle>
      <AlertDialogDescription>{m.ministry_backup_restore_confirm_desc()}</AlertDialogDescription>
    </AlertDialogHeader>
    <AlertDialogFooter>
      <AlertDialogCancel>{m.common_action_cancel()}</AlertDialogCancel>
      <AlertDialogAction onclick={() => void confirmRestore()}>
        {m.ministry_backup_restore_btn()}
      </AlertDialogAction>
    </AlertDialogFooter>
  </AlertDialogContent>
</AlertDialog>
