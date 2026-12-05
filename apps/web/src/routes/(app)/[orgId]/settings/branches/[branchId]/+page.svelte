<!--
@component BranchDetailsPage
Dedicated page for viewing a specific branch with inner tabs (overview, classes, rooms, sub-units, staff, stats).
-->
<script lang="ts">
import * as m from "$lib/paraglide/messages";
import { page } from "$app/state";
import { goto } from "$app/navigation";
import { untrack } from "svelte";
import { api, type OrgUnitDto, extractErrorMessage } from "$lib/api";
import { tabsStore } from "$lib/stores";
import { toast } from "@orbis/ui";

import BranchDetailsView from "$lib/features/settings/components/branch-details-view.svelte";
import BranchSheet from "$lib/features/settings/components/branch-sheet.svelte";

let orgId = $derived((page.params.orgId as string) || "");
let branchId = $derived((page.params.branchId as string) || "");

let branch = $state<OrgUnitDto | null>(null);
let isLoading = $state(true);
let isEditSheetOpen = $state(false);
let activeRequestId = 0;

async function loadBranch(targetBranchId = branchId) {
  if (!targetBranchId) return;
  const requestId = ++activeRequestId;
  isLoading = true;
  branch = null;
  try {
    const data = await api.getOrgUnit(targetBranchId);
    if (requestId !== activeRequestId) return;
    branch = data;
  } catch (err) {
    if (requestId !== activeRequestId) return;
    toast.error(extractErrorMessage(err));
  } finally {
    if (requestId === activeRequestId) {
      isLoading = false;
    }
  }
}

$effect(() => {
  const id = branchId;
  if (!id) return;
  untrack(() => {
    void loadBranch(id);
  });
});

$effect(() => {
  const title = branch?.name_ar || branch?.name;
  if (orgId && branchId && title) {
    const targetPath = `/${orgId}/settings/branches/${branchId}`;
    untrack(() => tabsStore.setRouteTitle(orgId, targetPath, title));
  }
});

function handleBack() {
  goto(`/${orgId}/settings/branches`);
}
</script>

<svelte:head>
  <title>{branch?.name_ar || branch?.name || m.ui_copy_branch_details_187be91b()} | Orbis</title>
</svelte:head>

<div class="h-full w-full overflow-y-auto p-6 scrollbar-hide text-start font-sans">
  {#if isLoading}
    <div class="h-96 rounded-xl border border-border/40 bg-muted/20 animate-pulse"></div>
  {:else if !branch}
    <div class="py-16 text-center text-xs text-muted-foreground">
      {m.ui_copy_branch_not_found_fc4fef56()}
    </div>
  {:else}
    <BranchDetailsView
      {orgId}
      {branch}
      onBack={handleBack}
      onEdit={() => (isEditSheetOpen = true)}
    />

    <BranchSheet
      bind:open={isEditSheetOpen}
      {orgId}
      {branch}
      onSuccess={() => {
        loadBranch();
      }}
    />
  {/if}
</div>
