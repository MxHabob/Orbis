<script lang="ts">
import type { Snippet } from "svelte";

interface Props {
  rtl: boolean;
  loadMoreError: unknown;
  emptyTitle: string;
  emptyDescription: string;
  emptyActions?: Snippet;
  onRetry: () => void;
}

let {
  rtl,
  loadMoreError,
  emptyTitle,
  emptyDescription,
  emptyActions,
  onRetry,
}: Props = $props();
</script>

{#if loadMoreError}
  <div class="orbis-empty-wrap" role="alert">
    <div class="orbis-empty-title">
      {rtl ? "تعذر تحميل السجلات" : "Couldn't load records"}
    </div>
    <div class="orbis-empty-desc">
      {loadMoreError instanceof Error ? loadMoreError.message : String(loadMoreError)}
    </div>
    <button type="button" class="orbis-load-retry" onclick={onRetry}>
      {rtl ? "إعادة المحاولة" : "Retry"}
    </button>
  </div>
{:else}
  <div class="orbis-empty-wrap">
    <div class="orbis-empty-title">{emptyTitle}</div>
    {#if emptyDescription}
      <div class="orbis-empty-desc">{emptyDescription}</div>
    {/if}
    {#if emptyActions}
      <div class="mt-3">{@render emptyActions()}</div>
    {/if}
  </div>
{/if}
