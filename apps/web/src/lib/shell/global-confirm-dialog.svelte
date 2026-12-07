<script lang="ts">
import { confirmStore } from "$lib/stores/confirm.svelte";
import * as m from "$lib/paraglide/messages";
import { getLocale } from "$lib/paraglide/runtime";
import { Button } from "@orbis/ui/button";
import { HoldButton } from "@orbis/ui/hold-button";
import {
  Dialog,
  DialogContent,
  DialogDescription,
  DialogFooter,
  DialogHeader,
  DialogTitle,
} from "@orbis/ui/dialog";

function handleOpenChange(open: boolean) {
  if (!open && confirmStore.isOpen) {
    confirmStore.respond("cancel");
  }
}
</script>

<Dialog open={confirmStore.isOpen} onOpenChange={handleOpenChange}>
  <DialogContent class="sm:max-w-md">
    {#if confirmStore.options}
      <div
        class="flex flex-col gap-4"
        dir={getLocale() === "ar" ? "rtl" : "ltr"}
      >
        <DialogHeader>
          <DialogTitle>{confirmStore.options.title}</DialogTitle>
          <DialogDescription>
            {confirmStore.options.description}
          </DialogDescription>
        </DialogHeader>
        <DialogFooter>
          <Button
            type="button"
            variant="outline"
            onclick={() => confirmStore.respond("cancel")}
          >
            {confirmStore.options.cancelText || m.common_action_cancel()}
          </Button>
          {#if confirmStore.options.secondaryText}
            <Button
              type="button"
              variant={confirmStore.options.secondaryVariant ?? "destructive"}
              onclick={() => confirmStore.respond("secondary")}
            >
              {confirmStore.options.secondaryText}
            </Button>
          {/if}
          {#if confirmStore.options.requireHold}
            <HoldButton
              variant={confirmStore.options.variant ?? "destructive"}
              duration={confirmStore.options.holdDurationMs ?? 1200}
              onComplete={() => confirmStore.respond("confirm")}
            >
              {#snippet children({ holding })}
                {holding
                  ? m.common_hold_to_confirm({
                      label: confirmStore.options?.confirmText ?? "",
                    })
                  : confirmStore.options?.confirmText}
              {/snippet}
            </HoldButton>
          {:else}
            <Button
              type="button"
              variant={confirmStore.options.variant ?? "default"}
              onclick={() => confirmStore.respond("confirm")}
            >
              {confirmStore.options.confirmText}
            </Button>
          {/if}
        </DialogFooter>
      </div>
    {/if}
  </DialogContent>
</Dialog>
