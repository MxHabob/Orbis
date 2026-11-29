<!--
@component ComboboxDropdown
A generic searchable dropdown (combobox) using Svelte 5 runes and bits-ui Popover,
with automatic search focus on open and full arrow-key navigation.
-->
<script lang="ts">
import { Popover, PopoverTrigger, PopoverContent } from "../popover/index.js";
import { Button } from "../button/index.js";
import {
  cn,
  handleListSearchKeydown,
  scrollListOptionIntoView,
} from "../../../utils.js";
import { Check, ChevronUpDown, Search, XMark } from "@orbis/icons";
import { tick } from "svelte";

interface ComboboxItem {
  id: string;
  label: string;
  value: string;
}

let {
  placeholder = "Select item...",
  searchPlaceholder = "Search...",
  emptyText = "No items found.",
  selectedItem = $bindable(undefined),
  items = [],
  class: className,
  contentClass,
  onSelect,
}: {
  placeholder?: string;
  searchPlaceholder?: string;
  emptyText?: string;
  selectedItem?: ComboboxItem;
  items: ComboboxItem[];
  class?: string;
  contentClass?: string;
  onSelect?: (item: ComboboxItem) => void;
} = $props();

const instanceId = $props.id();
const listboxId = $derived(`combobox-dropdown-listbox-${instanceId}`);

let isOpen = $state(false);
let searchQuery = $state("");
let highlightedIndex = $state(0);
let searchInput = $state<HTMLInputElement | null>(null);
let triggerRef = $state<HTMLButtonElement | null>(null);

const filteredItems = $derived(
  searchQuery.trim() === ""
    ? items
    : items.filter(
        (item) =>
          item.label.toLowerCase().includes(searchQuery.toLowerCase()) ||
          item.value.toLowerCase().includes(searchQuery.toLowerCase()),
      ),
);

const effectiveHighlightedIndex = $derived(
  filteredItems.length === 0
    ? -1
    : Math.min(Math.max(highlightedIndex, 0), filteredItems.length - 1),
);

function getOptionDomId(index: number): string {
  return `combobox-dropdown-${instanceId}-opt-${index}`;
}

const activeDescendantId = $derived(
  isOpen && effectiveHighlightedIndex >= 0
    ? getOptionDomId(effectiveHighlightedIndex)
    : undefined,
);

function focusSearchInput() {
  requestAnimationFrame(() => {
    searchInput?.focus();
  });
}

function handleOpenChange(open: boolean) {
  isOpen = open;
  if (open) {
    searchQuery = "";
    const currentIdx = selectedItem
      ? filteredItems.findIndex((item) => item.value === selectedItem?.value)
      : -1;
    highlightedIndex = currentIdx >= 0 ? currentIdx : 0;
    void tick().then(() => {
      focusSearchInput();
      if (highlightedIndex > 0) {
        scrollListOptionIntoView(getOptionDomId(highlightedIndex));
      }
    });
  } else {
    searchQuery = "";
  }
}

function closePopover(restoreFocus = false) {
  isOpen = false;
  searchQuery = "";
  if (restoreFocus) {
    void tick().then(() => triggerRef?.focus());
  }
}

function handleSelect(item: ComboboxItem | undefined) {
  if (!item) return;
  selectedItem = item;
  onSelect?.(item);
  closePopover(true);
}

function clearSearch() {
  searchQuery = "";
  highlightedIndex = 0;
  searchInput?.focus();
}

function handleSearchInput(event: Event) {
  const target = event.currentTarget;
  if (!(target instanceof HTMLInputElement)) return;
  searchQuery = target.value;
  highlightedIndex = 0;
}

function handleKeydown(event: KeyboardEvent) {
  handleListSearchKeydown(event, {
    itemCount: filteredItems.length,
    currentIndex: effectiveHighlightedIndex,
    query: searchQuery,
    onHighlight: (nextIndex) => {
      highlightedIndex = nextIndex;
      scrollListOptionIntoView(getOptionDomId(nextIndex));
    },
    onSelect: (index) => {
      handleSelect(filteredItems[index]);
    },
    onClearQuery: clearSearch,
    onClose: () => closePopover(true),
  });
}
</script>

<Popover bind:open={isOpen} onOpenChange={handleOpenChange}>
  <PopoverTrigger>
    {#snippet child({ props })}
      <Button
        {...props}
        bind:ref={triggerRef}
        variant="outline"
        role="combobox"
        aria-expanded={isOpen}
        aria-haspopup="listbox"
        aria-controls={listboxId}
        class={cn(
          "w-full justify-between text-xs h-9 font-normal px-3 cursor-pointer",
          className,
          props.class as string,
        )}
      >
        <span class="truncate">
          {selectedItem ? selectedItem.label : placeholder}
        </span>
        <ChevronUpDown class="ms-2 h-4 w-4 shrink-0 opacity-50" />
      </Button>
    {/snippet}
  </PopoverTrigger>

  <PopoverContent
    align="start"
    sideOffset={4}
    onOpenAutoFocus={(e) => {
      e.preventDefault();
      focusSearchInput();
    }}
    class={cn(
      "flex flex-col w-[var(--bits-popover-anchor-width)] min-w-[min(16rem,calc(100dvw-1rem))] max-w-[calc(100dvw-1rem)] p-0 shadow-xl rounded-xl border border-border bg-popover text-popover-foreground z-50 overflow-hidden",
      contentClass,
    )}
    style="font-family: var(--font-sans); max-height: min(70dvh, 24rem);"
  >
    <!-- Search Header (aligned with SearchModal) -->
    <div class="shrink-0 border-b border-border/60 p-2">
      <div
        class="flex items-center gap-2 rounded-lg border border-input bg-background px-2.5 py-1 shadow-xs transition-colors focus-within:border-ring focus-within:ring-2 focus-within:ring-ring/20"
      >
        <Search class="size-3.5 shrink-0 text-muted-foreground" />
        <input
          bind:this={searchInput}
          type="text"
          dir="auto"
          autocomplete="off"
          placeholder={searchPlaceholder}
          aria-label={searchPlaceholder}
          aria-controls={listboxId}
          aria-activedescendant={activeDescendantId}
          value={searchQuery}
          oninput={handleSearchInput}
          onkeydown={handleKeydown}
          class="min-w-0 flex-1 bg-transparent py-1 text-xs text-foreground outline-none placeholder:text-muted-foreground focus-visible:outline-none focus-visible:ring-0 focus-visible:ring-offset-0"
        />
        {#if searchQuery}
          <button
            type="button"
            class="flex size-5 shrink-0 items-center justify-center rounded text-muted-foreground transition-colors hover:bg-muted hover:text-foreground cursor-pointer"
            aria-label="Clear search"
            onclick={clearSearch}
          >
            <XMark class="size-3.5" />
          </button>
        {/if}
      </div>
    </div>

    <!-- Items List -->
    <div
      id={listboxId}
      role="listbox"
      class="min-h-0 flex-1 overflow-y-auto overscroll-contain p-1.5 flex flex-col gap-0.5 scrollbar-thin"
      style="max-height: min(16rem, calc(70dvh - 4rem));"
    >
      {#if filteredItems.length === 0}
        <div class="px-3 py-5 text-center text-xs text-muted-foreground">
          {emptyText}
        </div>
      {:else}
        {#each filteredItems as item, idx (item.id)}
          {@const isHighlighted = idx === effectiveHighlightedIndex}
          {@const isSelected = selectedItem?.value === item.value}
          <button
            id={getOptionDomId(idx)}
            type="button"
            role="option"
            aria-selected={isSelected}
            tabindex={-1}
            onmouseenter={() => (highlightedIndex = idx)}
            onclick={() => handleSelect(item)}
            class={cn(
              "w-full flex items-center justify-between gap-2 rounded-lg px-2.5 py-2 text-start text-xs transition-colors cursor-pointer outline-none",
              isHighlighted
                ? "bg-accent text-accent-foreground font-medium"
                : "text-foreground hover:bg-accent/40 hover:text-accent-foreground",
            )}
          >
            <span class="truncate" dir="auto">{item.label}</span>
            {#if isSelected}
              <Check class="h-3.5 w-3.5 text-primary shrink-0" />
            {/if}
          </button>
        {/each}
      {/if}
    </div>
  </PopoverContent>
</Popover>
