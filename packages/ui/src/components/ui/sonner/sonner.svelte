<script lang="ts">
import { fly } from "svelte/transition";
import { XMark } from "@orbis/icons";
import { Button } from "../button/index.js";
import { LoadingIndicator } from "../loading-indicator/index.js";
import { Progress } from "../progress/index.js";
import { toastStore } from "./toast-state.svelte.js";

type ToasterPosition =
  | "top-left"
  | "top-center"
  | "top-right"
  | "bottom-left"
  | "bottom-center"
  | "bottom-right";

let {
  position = "bottom-right",
  ...restProps
}: {
  position?: ToasterPosition;
  [key: string]: unknown;
} = $props();

const visibleToasts = $derived(toastStore.toasts.filter((item) => item.open));
const flyY = $derived(position.startsWith("top") ? -8 : 8);
</script>

<div class="toaster" data-position={position} {...restProps}>
  {#each visibleToasts as item (item.id)}
    <div
      class="toast-item"
      data-variant={item.variant}
      role={item.variant === "error" || item.variant === "destructive" ? "alert" : "status"}
      aria-live={item.variant === "error" || item.variant === "destructive" ? "assertive" : "polite"}
      in:fly={{ y: flyY, duration: 140 }}
      out:fly={{ y: flyY, duration: 100 }}
    >
      <div class="toast-main">
        {#if item.variant === "spinner" || item.variant === "progress"}
          <LoadingIndicator size={14} class="mt-0.5 shrink-0 text-primary" aria-hidden="true" />
        {:else}
          <span class="toast-dot" aria-hidden="true"></span>
        {/if}

        <div class="toast-content">
          <div class="toast-heading">
            <strong>{typeof item.title === "string" ? item.title : ""}</strong>
            {#if item.variant === "progress"}
              <span class="toast-percent">{Math.round(item.progress ?? 0)}%</span>
            {/if}
          </div>
          {#if item.description}
            <p class="toast-desc">{item.description}</p>
          {/if}
        </div>

        <button
          type="button"
          class="toast-close"
          aria-label="Close"
          onclick={() => toastStore.dismiss(item.id)}
        >
          <XMark size={13} />
        </button>
      </div>

      {#if item.variant === "progress"}
        <Progress value={item.progress ?? 0} class="toast-progress" />
      {/if}

      {#if item.action || item.footer}
        <div class="toast-meta">
          {#if item.footer}<span class="toast-footer">{item.footer}</span>{/if}
          {#if item.action}
            <Button
              size="xs"
              variant="outline"
              class="h-6 px-2 text-[11px]"
              onclick={item.action.onClick}
            >
              {item.action.label}
            </Button>
          {/if}
        </div>
      {/if}
    </div>
  {/each}
</div>

<style>
  .toaster {
    position: fixed;
    z-index: 100;
    display: flex;
    width: min(350px, calc(100dvw - 2rem));
    max-width: calc(100dvw - 1rem);
    flex-direction: column;
    gap: 0.45rem;
    pointer-events: none;
  }
  .toaster[data-position="top-left"] { top: 1rem; left: 1rem; }
  .toaster[data-position="top-center"] { top: 1rem; left: 50%; transform: translateX(-50%); }
  .toaster[data-position="top-right"] { top: 1rem; right: 1rem; }
  .toaster[data-position="bottom-left"] { bottom: 1rem; left: 1rem; }
  .toaster[data-position="bottom-center"] { bottom: 1rem; left: 50%; transform: translateX(-50%); }
  .toaster[data-position="bottom-right"] { right: 1rem; bottom: 1rem; }

  .toast-item {
    pointer-events: auto;
    display: flex;
    flex-direction: column;
    gap: 0.4rem;
    padding: 0.625rem 0.75rem;
    color: var(--color-popover-foreground);
    background: var(--color-popover);
    border: 1px solid var(--color-border);
    border-radius: 0.375rem;
    box-shadow: 0 2px 8px rgb(0 0 0 / 6%);
  }

  .toast-main {
    display: flex;
    align-items: flex-start;
    gap: 0.55rem;
  }

  .toast-dot {
    width: 0.4375rem;
    height: 0.4375rem;
    margin-top: 0.35rem;
    flex-shrink: 0;
    border-radius: 9999px;
    background: var(--color-muted-foreground);
  }

  [data-variant="success"] .toast-dot { background: var(--color-success); }
  [data-variant="error"] .toast-dot,
  [data-variant="destructive"] .toast-dot { background: var(--color-destructive); }
  [data-variant="warning"] .toast-dot { background: var(--color-warning); }
  [data-variant="info"] .toast-dot { background: var(--color-info); }
  [data-variant="ai"] .toast-dot { background: var(--color-primary); }

  .toast-content {
    min-width: 0;
    flex: 1;
  }

  .toast-heading {
    display: flex;
    align-items: baseline;
    justify-content: space-between;
    gap: 0.5rem;
    font-size: 0.78125rem;
    line-height: 1.4;
  }

  .toast-heading strong {
    font-weight: 500;
    word-break: break-word;
  }

  .toast-percent {
    flex-shrink: 0;
    font-family: var(--font-mono, monospace);
    font-size: 0.6875rem;
    color: var(--color-muted-foreground);
  }

  .toast-desc {
    margin: 0.125rem 0 0;
    color: var(--color-muted-foreground);
    font-size: 0.71875rem;
    line-height: 1.4;
    display: -webkit-box;
    -webkit-line-clamp: 2;
    line-clamp: 2;
    -webkit-box-orient: vertical;
    overflow: hidden;
  }

  .toast-close {
    display: flex;
    flex: 0 0 auto;
    align-items: center;
    justify-content: center;
    width: 1.25rem;
    height: 1.25rem;
    color: var(--color-muted-foreground);
    background: transparent;
    border: 0;
    border-radius: 0.25rem;
    cursor: pointer;
    transition: color 120ms ease, background-color 120ms ease;
  }

  .toast-close:hover {
    color: var(--color-foreground);
    background: var(--color-muted);
  }

  .toast-progress {
    height: 0.1875rem;
    border-radius: 9999px;
  }

  .toast-meta {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 0.5rem;
    padding-inline-start: 1rem;
  }

  .toast-footer {
    color: var(--color-muted-foreground);
    font-size: 0.6875rem;
  }

  @media (max-width: 640px) {
    .toaster {
      right: auto;
      left: auto;
      width: min(350px, calc(100dvw - 1.5rem));
      max-width: calc(100dvw - 1rem);
      transform: none;
    }
    .toaster[data-position$="-left"] { left: 0.75rem; }
    .toaster[data-position$="-center"] { left: 50%; transform: translateX(-50%); }
    .toaster[data-position$="-right"] { right: 0.75rem; }
    .toaster[data-position^="top-"] { top: 0.75rem; bottom: auto; }
    .toaster[data-position^="bottom-"] { top: auto; bottom: 0.75rem; }
  }
</style>
