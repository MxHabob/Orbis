<script lang="ts">
import * as m from "$lib/paraglide/messages";
import type { OrbisApp } from "@orbis/app-store";
import { l } from "$lib/core/i18n";
import { Button } from "@orbis/ui/button";
import AppConnectForm from "./app-connect-form.svelte";
import { Sheet, SheetContent, SheetHeader, SheetTitle } from "@orbis/ui/sheet";
import { confirmStore } from "$lib/stores/confirm.svelte";

let {
  open = $bindable(false),
  app,
  initialValues = {},
  submitting = false,
  disconnecting = false,
  connected = false,
  error = null,
  onsubmit,
  onsolverdownload,
  ondisconnect,
}: {
  open: boolean;
  app: OrbisApp;
  initialValues?: Record<string, unknown>;
  submitting?: boolean;
  disconnecting?: boolean;
  connected?: boolean;
  error?: string | null;
  onsubmit: (values: Record<string, unknown>) => void;
  onsolverdownload: (values: Record<string, unknown>) => void;
  ondisconnect?: () => void;
} = $props();

const appName = $derived(l(app.name_ar, app.name) ?? app.name);
const formId = $derived(`app-connect-form-${app.id}`);

async function handleDisconnectClick() {
  const confirmed = await confirmStore.prompt({
    title: m.ui_integration_disconnect_confirm_title({ name: appName }),
    description: m.ui_integration_disconnect_confirm_description(),
    confirmText: m.ui_copy_disconnect_c584faa5(),
    cancelText: m.common_action_cancel(),
    variant: "destructive",
  });
  if (!confirmed) return;
  ondisconnect?.();
}
</script>

<Sheet bind:open={open}>
  <SheetContent
    side="end"
    contentClass="data-[side=end]:w-[min(32rem,calc(100dvw-1rem))] data-[side=end]:sm:max-w-[min(32rem,calc(100dvw-1rem))]"
    class="flex h-full flex-col overflow-hidden p-0"
  >
    <SheetHeader class="shrink-0 border-b border-border/50 px-6 py-5 text-start">
      <SheetTitle class="text-base font-semibold">
        {m.ui_copy_configuration_9ecff7d2()} — {appName}
      </SheetTitle>
      <p class="text-xs text-muted-foreground">
        {m.ui_integration_connect_for_automation({ name: appName })}
      </p>
    </SheetHeader>
    <div class="min-h-0 flex-1 overflow-y-auto overscroll-contain p-6 scrollbar-hide">
      {#if error}
        <p class="mb-4 text-xs text-destructive" role="alert">{error}</p>
      {/if}
      {#key `${app.id}-${open}`}
        <AppConnectForm
          appId={app.id}
          {formId}
          settings={app.settings}
          {initialValues}
          {submitting}
          {onsubmit}
          {onsolverdownload}
        />
      {/key}
    </div>
    <footer class="shrink-0 border-t border-border/50 bg-background px-6 py-4">
      <div class="flex items-center gap-2">
        <Button
          type="submit"
          form={formId}
          class="flex-1"
          size="sm"
          disabled={submitting || disconnecting}
        >
          {submitting
            ? m.setup_connection_connecting()
            : (l(app.submit_label_ar, app.submit_label) || m.ui_copy_save_connect_3d45edcd())}
        </Button>
        {#if connected && ondisconnect}
          <Button
            type="button"
            variant="outline"
            size="sm"
            class="text-destructive hover:bg-destructive/10 hover:text-destructive border-destructive/30"
            disabled={disconnecting || submitting}
            onclick={handleDisconnectClick}
          >
            {disconnecting ? m.setup_connection_connecting() : m.ui_copy_disconnect_c584faa5()}
          </Button>
        {/if}
      </div>
    </footer>
  </SheetContent>
</Sheet>
