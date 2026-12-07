<!--
@component ActivationDialog
Product key activation dialog. Can be opened from:
- Upgrade dialog
- Settings → License & Billing
- License expired banner
-->
<script lang="ts">
import * as m from "$lib/paraglide/messages";
import {
  Dialog,
  DialogContent,
  DialogHeader,
  DialogTitle,
  DialogDescription,
} from "@orbis/ui/dialog";
import { licenseStore } from "$lib/stores";
import LicenseActivationForm from "./license-activation-form.svelte";

let { open = $bindable(false) }: { open: boolean } = $props();

let formRef: LicenseActivationForm | undefined = $state();
let closeTimer: ReturnType<typeof setTimeout> | null = null;

function clearCloseTimer() {
  if (closeTimer) {
    clearTimeout(closeTimer);
    closeTimer = null;
  }
}

function handleClose() {
  clearCloseTimer();
  open = false;
  formRef?.reset();
}

function handleSuccess(action: "activate" | "trial" | "deactivate") {
  if (action === "trial") {
    handleClose();
    return;
  }
  if (action === "activate") {
    clearCloseTimer();
    closeTimer = setTimeout(() => {
      handleClose();
    }, 1200);
  }
}
</script>

<Dialog
  bind:open
  onOpenChange={(v) => {
    if (!v) handleClose();
  }}
>
  <DialogContent showCloseButton={true} class="sm:max-w-[30rem] w-full">
    <DialogHeader>
      <DialogTitle>
        {licenseStore.isActive ? m.license_active_title() : m.license_activation_title()}
      </DialogTitle>
      <DialogDescription>
        {licenseStore.isActive ? m.license_active_description() : m.license_activation_desc()}
      </DialogDescription>
    </DialogHeader>

    <div class="pt-2">
      <LicenseActivationForm
        bind:this={formRef}
        showPlanSummary={true}
        showDeactivate={true}
        onCancel={handleClose}
        onSuccess={handleSuccess}
      />
    </div>
  </DialogContent>
</Dialog>
