<!--
  @component SearchableSelect
  A modern, responsive, reusable searchable select component modeled after SearchModal:
  - Built on Popover so the search input receives immediate focus on open without
    conflicts with native Select typeahead.
  - Full keyboard navigation (ArrowUp, ArrowDown, Home, End, Enter, Escape) with
    automatic scroll-into-view and mouse hover synchronization.
  - Anchor-matched width and logical RTL/LTR alignment.
-->
<script lang="ts" generics="T = any">
import * as m from "#lib/paraglide/messages";
import { l } from "#lib/core/i18n";
import { Check, ChevronDown, Plus, Search, XMark } from "@orbis/icons";
import { Button } from "@orbis/ui/button";
import { Popover, PopoverContent, PopoverTrigger } from "@orbis/ui/popover";
import {
  cn,
  handleListSearchKeydown,
  scrollListOptionIntoView,
} from "@orbis/ui/utils";
import { tick, type Snippet } from "svelte";

interface Props {
  value?: string | null;
  items?: T[];
  placeholder?: string;
  searchPlaceholder?: string;
  emptyText?: string;
  createLabel?: string;
  onCreate?: () => void;
  getItemValue?: (item: T) => string;
  getItemLabel?: (item: T) => string;
  getItemSubtitle?: (item: T) => string | undefined;
  getItemBadge?: (item: T) => string | undefined;
  getItemColor?: (item: T) => string | undefined;
  getItemSearchText?: (item: T) => string;
  showAllOption?: boolean;
  allOptionLabel?: string;
  allowClear?: boolean;
  clearLabel?: string;
  quickClear?: boolean;
  clearTitle?: string;
  required?: boolean;
  disabled?: boolean;
  size?: "sm" | "default";
  class?: string;
  wrapperClass?: string;
  contentClass?: string;
  id?: string;
  onchange?: (val: string | null) => void;
  itemSnippet?: Snippet<[T]>;
}

type NavigableOption =
  | {
      kind: "clear";
      id: string;
      value: null;
      label: string;
    }
  | {
      kind: "all";
      id: string;
      value: string;
      label: string;
    }
  | {
      kind: "item";
      id: string;
      value: string;
      label: string;
      subtitle?: string;
      badge?: string;
      color?: string;
      item: T;
    };

const CLEAR_SENTINEL = "__clear__";
const UUID_RE =
  /^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$/i;

let {
  value = $bindable<string | null>(),
  items = [],
  placeholder = m.shared_ui_select_placeholder(),
  searchPlaceholder = m.shared_ui_search_placeholder(),
  emptyText = m.shared_ui_select_no_results(),
  createLabel,
  onCreate,
  getItemValue = (item: any) => String(item?.id ?? item?.value ?? item ?? ""),
  getItemLabel = (item: any) => {
    if (!item) return "";
    if (typeof item === "string") return item;
    const localized = l(
      item.name_ar || item.nameAr || item.label_ar || item.title_ar,
      item.name_en ||
        item.nameEn ||
        item.name ||
        item.label ||
        item.title ||
        item.full_name,
    );
    if (localized) return localized;
    const composite = `${item.first_name || ""} ${item.last_name || ""}`.trim();
    if (composite) return composite;
    return String(
      item.full_name || item.name || item.label || item.code || item.id || "",
    );
  },
  getItemSubtitle = (item: any) => item?.subtitle || undefined,
  getItemBadge = (item: any) => item?.badge || item?.status || undefined,
  getItemColor = (item: any) =>
    typeof item?.color === "string" && item.color ? item.color : undefined,
  getItemSearchText,
  showAllOption = false,
  allOptionLabel = m.shared_ui_all(),
  allowClear = false,
  clearLabel = undefined,
  quickClear = false,
  clearTitle = m.shared_ui_clear_search(),
  required = false,
  disabled = false,
  size = "default",
  class: className = "",
  wrapperClass = "",
  contentClass = "",
  id = undefined,
  onchange = undefined,
  itemSnippet,
}: Props = $props();

const instanceId = $props.id();
const listboxId = $derived(`searchable-select-listbox-${instanceId}`);

let open = $state(false);
let searchQuery = $state("");
let highlightedIndex = $state(0);
let searchInput = $state<HTMLInputElement | null>(null);
let triggerRef = $state<HTMLButtonElement | null>(null);

const safeItems = $derived(Array.isArray(items) ? items : []);

const filteredItems = $derived.by(() => {
  if (!searchQuery.trim()) return safeItems;
  const q = searchQuery.toLowerCase().trim();
  return safeItems.filter((item: any) => {
    if (!item) return false;
    if (typeof item === "string") return item.toLowerCase().includes(q);
    const label = getItemLabel(item).toLowerCase();
    const sub = (getItemSubtitle(item) || "").toLowerCase();
    const val = getItemValue(item).toLowerCase();
    const nameAr = String(item.name_ar || item.nameAr || "").toLowerCase();
    const nameEn = String(
      item.name_en || item.nameEn || item.name || "",
    ).toLowerCase();
    const empNum = String(item.employee_number || "").toLowerCase();
    return (
      label.includes(q) ||
      sub.includes(q) ||
      val.includes(q) ||
      nameAr.includes(q) ||
      nameEn.includes(q) ||
      empNum.includes(q) ||
      (getItemSearchText?.(item).toLowerCase().includes(q) ?? false)
    );
  });
});

const navigableOptions = $derived.by<NavigableOption[]>(() => {
  const list: NavigableOption[] = [];
  if (allowClear) {
    list.push({
      kind: "clear",
      id: CLEAR_SENTINEL,
      value: null,
      label: clearLabel || placeholder,
    });
  }
  if (showAllOption) {
    list.push({
      kind: "all",
      id: "all",
      value: "all",
      label: allOptionLabel,
    });
  }
  for (const item of filteredItems) {
    const val = getItemValue(item);
    list.push({
      kind: "item",
      id: val,
      value: val,
      label: getItemLabel(item),
      subtitle: getItemSubtitle(item),
      badge: getItemBadge(item),
      color: getItemColor(item),
      item,
    });
  }
  return list;
});

const effectiveHighlightedIndex = $derived(
  navigableOptions.length === 0
    ? -1
    : Math.min(Math.max(highlightedIndex, 0), navigableOptions.length - 1),
);

function getOptionDomId(index: number): string {
  return `searchable-select-${instanceId}-opt-${index}`;
}

const activeDescendantId = $derived(
  open && effectiveHighlightedIndex >= 0
    ? getOptionDomId(effectiveHighlightedIndex)
    : undefined,
);

const selectedItem = $derived(
  safeItems.find((item: any) => getItemValue(item) === String(value || "")),
);

function isEmptyOrSentinel(val: string | null | undefined): boolean {
  return (
    val === undefined ||
    val === null ||
    val === "" ||
    val === "all" ||
    val === CLEAR_SENTINEL
  );
}

const hasSelection = $derived(!isEmptyOrSentinel(value));

const isUnresolvedUuidOrLoading = $derived(
  hasSelection &&
    !selectedItem &&
    (safeItems.length === 0 || UUID_RE.test(String(value))),
);

const displayLabel = $derived.by(() => {
  if (isEmptyOrSentinel(value)) {
    return showAllOption && value === "all" ? allOptionLabel : placeholder;
  }
  if (selectedItem) {
    return getItemLabel(selectedItem);
  }
  if (isUnresolvedUuidOrLoading) {
    return placeholder;
  }
  return String(value);
});

function focusSearchInput() {
  requestAnimationFrame(() => {
    searchInput?.focus();
  });
}

function handleOpenChange(isOpen: boolean) {
  open = isOpen;
  if (isOpen) {
    searchQuery = "";
    const currentIdx = navigableOptions.findIndex(
      (opt) => opt.kind === "item" && opt.value === String(value ?? ""),
    );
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
  open = false;
  searchQuery = "";
  if (restoreFocus) {
    void tick().then(() => triggerRef?.focus());
  }
}

function selectOption(option: NavigableOption | undefined) {
  if (!option) return;
  const normalized =
    option.kind === "clear" || !option.value ? null : option.value;
  value = normalized;
  onchange?.(normalized);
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
    itemCount: navigableOptions.length,
    currentIndex: effectiveHighlightedIndex,
    query: searchQuery,
    onHighlight: (nextIndex) => {
      highlightedIndex = nextIndex;
      scrollListOptionIntoView(getOptionDomId(nextIndex));
    },
    onSelect: (index) => {
      selectOption(navigableOptions[index]);
    },
    onClearQuery: clearSearch,
    onClose: () => closePopover(true),
  });
}

function handleQuickClear(e: MouseEvent) {
  e.stopPropagation();
  value = null;
  searchQuery = "";
  onchange?.(null);
}

function handleCreateClick(e: MouseEvent) {
  e.stopPropagation();
  closePopover(false);
  onCreate?.();
}

function isOptionSelected(option: NavigableOption): boolean {
  if (option.kind === "clear") return !hasSelection && value !== "all";
  if (option.kind === "all") return value === "all";
  return String(value ?? "") === option.value;
}
</script>

<div class={cn("flex w-full min-w-0 items-center gap-1", wrapperClass)}>
  <div class="min-w-0 flex-1">
    <Popover bind:open onOpenChange={handleOpenChange}>
      <PopoverTrigger
        bind:ref={triggerRef}
        {id}
        {disabled}
        role="combobox"
        aria-expanded={open}
        aria-haspopup="listbox"
        aria-controls={listboxId}
        aria-required={required ? "true" : undefined}
        title={displayLabel}
        class={cn(
          "btn-tactile bg-background border border-border focus-visible:border-ring focus-visible:ring-2 focus-visible:ring-ring/30 rounded-lg px-2.5 py-1.5 w-full flex items-center justify-between gap-2 text-start select-none outline-none cursor-pointer disabled:cursor-not-allowed disabled:opacity-50 overflow-hidden",
          size === "sm" ? "min-h-8 text-[11px]" : "min-h-9 text-xs",
          className,
        )}
      >
        <span
          class={cn(
            "flex min-w-0 flex-1 items-center gap-2 text-start leading-snug font-normal",
            (!hasSelection && !selectedItem && value !== "all") ||
              isUnresolvedUuidOrLoading
              ? "text-muted-foreground"
              : "text-foreground",
          )}
        >
          {#if selectedItem && getItemColor(selectedItem)}
            <span
              class="size-2.5 shrink-0 rounded-full ring-1 ring-border/50"
              style:background-color={getItemColor(selectedItem)}
              aria-hidden="true"
            ></span>
          {/if}
          <span class="line-clamp-2 break-words whitespace-normal">
            {displayLabel}
          </span>
        </span>
        <ChevronDown
          class={cn(
            "size-4 shrink-0 text-muted-foreground pointer-events-none transition-transform duration-150",
            open && "rotate-180",
          )}
        />
      </PopoverTrigger>

      <PopoverContent
        align="start"
        sideOffset={4}
        onOpenAutoFocus={(e) => {
          e.preventDefault();
          focusSearchInput();
        }}
        class={cn(
          "flex flex-col w-[var(--bits-popover-anchor-width)] min-w-[min(16rem,calc(100dvw-1rem))] max-w-[calc(100dvw-1rem)] p-0 shadow-xl rounded-xl border border-border bg-popover text-popover-foreground z-50 overflow-hidden font-sans text-xs",
          contentClass,
        )}
        style="max-height: min(70dvh, 26rem)"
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
                tabindex={-1}
                class="flex size-5 shrink-0 items-center justify-center rounded text-muted-foreground transition-colors hover:bg-muted hover:text-foreground cursor-pointer"
                aria-label={m.shared_ui_clear_search()}
                title={m.shared_ui_clear_search()}
                onclick={clearSearch}
              >
                <XMark class="size-3.5" />
              </button>
            {/if}
          </div>
        </div>

        <!-- Scrollable Options List -->
        <div
          id={listboxId}
          role="listbox"
          class="min-h-0 flex-1 overflow-y-auto overscroll-contain p-1.5 scrollbar-hide flex flex-col gap-0.5"
          style="max-height: min(18rem, calc(70dvh - 4rem))"
        >
          {#each navigableOptions as option, idx (option.kind === "item" ? `${option.id}-${idx}` : option.kind)}
            {@const isHighlighted = idx === effectiveHighlightedIndex}
            {@const isSelected = isOptionSelected(option)}
            <button
              id={getOptionDomId(idx)}
              type="button"
              role="option"
              aria-selected={isSelected}
              tabindex={-1}
              onmouseenter={() => (highlightedIndex = idx)}
              onclick={() => selectOption(option)}
              class={cn(
                "group flex w-full items-center justify-between gap-2 rounded-lg px-2.5 text-start text-xs transition-colors cursor-pointer outline-none",
                option.kind === "item" ? "py-1.5" : "py-2",
                isHighlighted
                  ? "bg-accent text-accent-foreground font-medium"
                  : "text-foreground hover:bg-accent/40 hover:text-accent-foreground",
                option.kind === "clear" && !isHighlighted && "text-muted-foreground",
              )}
            >
              {#if option.kind === "item"}
                {#if itemSnippet}
                  <div class="min-w-0 flex-1">
                    {@render itemSnippet(option.item)}
                  </div>
                {:else}
                  <div class="flex items-start justify-between w-full gap-2 min-w-0 flex-1">
                    <div class="flex min-w-0 flex-1 items-start gap-2 text-start">
                      {#if option.color}
                        <span
                          class="mt-1 size-2.5 shrink-0 rounded-full ring-1 ring-border/50"
                          style:background-color={option.color}
                          aria-hidden="true"
                        ></span>
                      {/if}
                      <div class="flex flex-col min-w-0 flex-1 text-start">
                        <span
                          class="whitespace-normal break-words font-medium text-xs leading-snug"
                          dir="auto"
                        >
                          {option.label}
                        </span>
                        {#if option.subtitle}
                          <span
                            class="text-[10px] font-sans tabular-nums text-muted-foreground/80 whitespace-normal break-words leading-tight mt-0.5"
                            dir="auto"
                          >
                            {option.subtitle}
                          </span>
                        {/if}
                      </div>
                    </div>
                    {#if option.badge}
                      <span class="text-[9px] px-1.5 py-0.5 rounded font-mono font-medium bg-muted text-muted-foreground shrink-0 self-center">
                        {option.badge}
                      </span>
                    {/if}
                  </div>
                {/if}
              {:else}
                <span class="truncate flex-1" dir="auto">{option.label}</span>
              {/if}

              {#if isSelected}
                <Check class="size-3.5 shrink-0 text-primary" />
              {/if}
            </button>
          {/each}

          {#if filteredItems.length === 0}
            <div class="flex min-h-20 flex-col items-center justify-center gap-2 px-4 py-5 text-center text-xs text-muted-foreground">
              <Search size={16} class="opacity-50" />
              <span>{emptyText}</span>
              {#if searchQuery}
                <button
                  type="button"
                  class="text-primary hover:underline cursor-pointer"
                  onclick={clearSearch}
                >
                  {m.shared_ui_clear_search()}
                </button>
              {/if}
            </div>
          {/if}
        </div>

        <!-- Sticky Bottom Create / Add Button -->
        {#if onCreate}
          <div class="shrink-0 border-t border-border/60 bg-popover p-1.5">
            <Button
              type="button"
              variant="ghost"
              size="xs"
              class="w-full text-[11px] h-7 text-primary hover:text-primary hover:bg-primary/10 justify-start gap-1.5 cursor-pointer font-medium rounded-lg"
              onclick={handleCreateClick}
            >
              <Plus size={12} />
              <span>{createLabel || m.shared_ui_add_new()}</span>
            </Button>
          </div>
        {/if}
      </PopoverContent>
    </Popover>
  </div>

  {#if quickClear && hasSelection && !disabled}
    <Button
      type="button"
      variant="ghost"
      size="icon"
      class="{size === 'sm' ? 'h-8 w-8' : 'h-9 w-9'} shrink-0 text-muted-foreground hover:text-destructive"
      onclick={handleQuickClear}
      title={clearTitle}
      aria-label={clearTitle}
    >
      <XMark size={13} />
    </Button>
  {/if}
</div>
