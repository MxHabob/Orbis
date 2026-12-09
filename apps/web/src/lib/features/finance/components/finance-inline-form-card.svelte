<script lang="ts">
import { onMount, type Snippet } from "svelte";
import * as m from "$lib/paraglide/messages";
import { Button } from "@orbis/ui/button";
import { Sheet, SheetContent, SheetTitle } from "@orbis/ui/sheet";
import { XMark } from "@orbis/icons";

let {
  title,
  contentClass = "gap-3",
  busy = false,
  errorMessage,
  metadata,
  repeatable = false,
  saveDisabled = false,
  onclose,
  onsave,
  actions,
  children,
}: {
  title: string;
  contentClass?: string;
  busy?: boolean;
  errorMessage?: string;
  metadata?: Snippet;
  repeatable?: boolean;
  saveDisabled?: boolean;
  onclose: () => void;
  onsave: (continueEntry: boolean) => void | Promise<void>;
  actions: Snippet<[Snippet | undefined]>;
  children: Snippet;
} = $props();

let host: HTMLDivElement;
let narrow = $state(false);
let showMetadata = $state(false);
const metadataId = $props.id();

onMount(() => {
  const update = () => {
    narrow = host.clientWidth < 560;
  };
  update();
  let frame = 0;
  const observer = new ResizeObserver(() => {
    cancelAnimationFrame(frame);
    frame = requestAnimationFrame(update);
  });
  observer.observe(host);
  return () => {
    observer.disconnect();
    cancelAnimationFrame(frame);
  };
});
</script>

{#snippet continueButton()}
  <Button type="submit" variant="outline" size="sm" disabled={busy || saveDisabled} data-continue-entry>
    {m.finance_ui_save_and_continue()}
  </Button>
{/snippet}

{#snippet entryForm(inSheet: boolean)}
  <form
    aria-label={title}
    aria-busy={busy}
    class="flex min-h-0 min-w-0 flex-col text-start {inSheet ? 'h-full' : 'max-h-[min(78dvh,48rem)] overflow-hidden rounded-lg border bg-card'}"
    onsubmit={(event) => {
      event.preventDefault();
      if (!busy && !saveDisabled) void onsave(event.submitter?.hasAttribute("data-continue-entry") ?? false);
    }}
  >
    <div class="flex shrink-0 items-center gap-2 border-b px-3 py-1.5">
      {#if inSheet}
        <SheetTitle class="me-auto text-sm font-semibold">{title}</SheetTitle>
      {:else}
        <h2 class="me-auto text-sm font-semibold">{title}</h2>
      {/if}
      {#if metadata}
        <Button type="button" variant="ghost" size="sm" aria-expanded={showMetadata} aria-controls={metadataId} onclick={() => { showMetadata = !showMetadata; }}>
          {m.finance_ui_voucher_details()}
        </Button>
      {/if}
      <Button type="button" variant="ghost" size="icon-sm" aria-label={m.finance_ui_cancel()} disabled={busy} onclick={onclose}>
        <XMark size={16} />
      </Button>
    </div>

    <div class="min-h-0 flex-1 overflow-y-auto overscroll-contain px-3 py-3">
      {#if metadata}
        <fieldset id={metadataId} hidden={!showMetadata} disabled={busy} class="mb-3 min-w-0 rounded-md border bg-muted/30 p-2">
          {@render metadata()}
        </fieldset>
      {/if}
      <fieldset disabled={busy} class="flex min-w-0 flex-col {contentClass}">
        {@render children()}
      </fieldset>
    </div>

    <div class="shrink-0 border-t px-3 py-2">
      {#if errorMessage}
        <p class="mb-2 rounded-md bg-destructive/5 px-3 py-2 text-sm text-destructive" role="alert">{errorMessage}</p>
      {/if}
      {@render actions(repeatable && !inSheet ? continueButton : undefined)}
    </div>
  </form>
{/snippet}

<div bind:this={host}>
  {#if narrow}
    <Sheet open={true} onOpenChange={(open) => { if (!open && !busy) onclose(); }}>
      <SheetContent
        showCloseButton={false}
        class="flex flex-col p-0"
        contentClass="p-0"
        style="width: min(100dvw, var(--container-2xl, 42rem)); max-width: 100dvw"
        escapeKeydownBehavior={busy ? "ignore" : "close"}
        interactOutsideBehavior="ignore"
      >
        <div class="@container/workspace h-full min-h-0">
          {@render entryForm(true)}
        </div>
      </SheetContent>
    </Sheet>
  {:else}
    {@render entryForm(false)}
  {/if}
</div>
