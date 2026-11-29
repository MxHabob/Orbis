<script lang="ts">
import { Button } from "@orbis/ui/button";
import { LoadingIndicator } from "@orbis/ui";
import { Clock } from "@orbis/icons";
import { sessionManager } from "$lib/stores";
import * as m from "$lib/paraglide/messages";

function formatCountdown(totalSecs: number): string {
  const mins = Math.floor(totalSecs / 60);
  const secs = totalSecs % 60;
  return `${String(mins).padStart(2, "0")}:${String(secs).padStart(2, "0")}`;
}

async function handleAction() {
  if (sessionManager.expiryReason === "absolute") {
    sessionManager.openReauthModal(
      "SESSION_ABSOLUTE_EXPIRED",
      m.session_warning_max_reached(),
    );
    return;
  }
  await sessionManager.extendSession(false);
}
</script>

{#if sessionManager.warningVisible && !sessionManager.reauthRequired}
  <div
    class="fixed bottom-4 end-4 z-50 flex max-w-md items-center gap-3 rounded-lg border border-amber-500/40 bg-card px-4 py-3 shadow-lg"
    role="status"
    aria-live="polite"
  >
    <div class="flex h-8 w-8 shrink-0 items-center justify-center rounded-md bg-amber-500/15 text-amber-600 dark:text-amber-400">
      <Clock size={16} />
    </div>
    <div class="min-w-0 flex-1 text-start">
      <p class="text-xs font-semibold text-foreground">
        {#if sessionManager.expiryReason === "absolute"}
          {m.session_warning_expiring_absolute()}
        {:else}
          {m.session_warning_expiring_idle()}
        {/if}
        <span class="ms-1 font-mono text-amber-600 dark:text-amber-400">
          {formatCountdown(sessionManager.secondsRemaining)}
        </span>
      </p>
      <p class="text-[11px] text-muted-foreground">
        {m.session_warning_extend_hint()}
      </p>
    </div>
    <Button
      type="button"
      size="sm"
      variant="default"
      class="h-8 shrink-0 gap-1.5 px-3 text-xs"
      disabled={sessionManager.isExtending}
      onclick={handleAction}
    >
      {#if sessionManager.isExtending}
        <LoadingIndicator size={12} />
      {/if}
      <span>
        {sessionManager.expiryReason === "absolute"
          ? m.session_warning_reverify()
          : m.session_warning_extend()}
      </span>
    </Button>
  </div>
{/if}
