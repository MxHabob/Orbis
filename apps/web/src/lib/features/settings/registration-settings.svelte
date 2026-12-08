<script lang="ts">
import * as m from "$lib/paraglide/messages";
import { useQueryClient } from "@tanstack/svelte-query";
import { toast } from "@orbis/ui";
import { extractErrorMessage, queryKeys } from "$lib/api";
import {
  createOrganizationQuery,
  createOrgSettingsQuery,
  createUpdateOrgSettingsMutation,
} from "./queries";
import RegistrationSettingsForm from "./components/registration-settings-form.svelte";
import SettingsFormSkeleton from "$lib/shared/skeletons/settings-form-skeleton.svelte";

let { orgId }: { orgId: string } = $props();
const queryClient = useQueryClient();

// Query & Mutation
const orgQuery = createOrganizationQuery(() => orgId);
const settingsQuery = createOrgSettingsQuery(() => orgId);
const updateSettingsMutation = createUpdateOrgSettingsMutation();

const isSaving = $derived(updateSettingsMutation.isPending);
const isLoading = $derived(orgQuery.isLoading);

async function handleSave(registrationConfig: any): Promise<boolean> {
  if (!orgId) return false;

  try {
    const currentSettings = settingsQuery.data;
    const updatedSettings = {
      ...currentSettings,
      admission: registrationConfig.admission,
      enrollment: registrationConfig.enrollment ?? currentSettings?.enrollment,
      student_sort:
        registrationConfig.student_sort ?? currentSettings?.student_sort,
    };
    await updateSettingsMutation.mutateAsync(updatedSettings as any);
    await Promise.all([
      queryClient.invalidateQueries({ queryKey: queryKeys.student.all }),
      queryClient.invalidateQueries({ queryKey: queryKeys.academic.all }),
    ]);
    toast.success(m.settings_registration_save_success());
    return true;
  } catch (e: unknown) {
    toast.error(
      m.settings_registration_save_error({ error: extractErrorMessage(e) }),
    );
    return false;
  }
}
</script>

<div class="h-full w-full flex flex-col overflow-hidden bg-background">
  <main class="min-h-0 flex-1 overflow-y-auto p-6 scrollbar-hide">
    <div class="w-full max-w-7xl mx-auto flex flex-col gap-6">
      {#if isLoading}
        <SettingsFormSkeleton />
      {:else if orgQuery.data}
        {#key orgQuery.data}
          <RegistrationSettingsForm
            org={orgQuery.data}
            {isSaving}
            onsave={handleSave}
          />
        {/key}
      {/if}
    </div>
  </main>
</div>
