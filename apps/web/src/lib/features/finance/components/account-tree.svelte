<script lang="ts">
import { untrack } from "svelte";
import * as m from "$lib/paraglide/messages";
import { formatCurrency, l } from "$lib/core/i18n";
import { Button } from "@orbis/ui/button";
import { ChevronDown, Folder, FolderOpen } from "@orbis/icons";
import SearchField from "$lib/shared/components/search-field.svelte";
import type { AccountNode } from "../account-hierarchy";

let {
  accounts,
  selectedAccountId,
  disabled = false,
  onSelectAccount,
}: {
  accounts: AccountNode[];
  selectedAccountId: string | null;
  disabled?: boolean;
  onSelectAccount: (account: AccountNode) => void;
} = $props();

let search = $state("");
let expanded = $state(new Set<string>());
const query = $derived(search.trim().toLocaleLowerCase());

function findAncestors(nodes: AccountNode[], id: string): string[] | undefined {
  for (const node of nodes) {
    if (node.id === id) return [];
    const ancestors = findAncestors(node.children, id);
    if (ancestors) return [node.id, ...ancestors];
  }
}

$effect(() => {
  const ancestors = selectedAccountId
    ? findAncestors(accounts, selectedAccountId)
    : undefined;
  if (ancestors?.length)
    expanded = new Set([...untrack(() => expanded), ...ancestors]);
});

function visibleNodes(nodes: AccountNode[]): AccountNode[] {
  if (!query) return nodes;
  return nodes.flatMap((node) => {
    const match = [node.code, node.name, node.name_ar].some((value) =>
      value?.toLocaleLowerCase().includes(query),
    );
    if (match) return [node];
    const children = visibleNodes(node.children);
    return children.length ? [{ ...node, children }] : [];
  });
}

const filtered = $derived(visibleNodes(accounts));

function branchIds(nodes: AccountNode[]): string[] {
  return nodes.flatMap((node) =>
    node.children.length ? [node.id, ...branchIds(node.children)] : [],
  );
}

function toggle(id: string) {
  const next = new Set(expanded);
  if (next.has(id)) next.delete(id);
  else next.add(id);
  expanded = next;
}

function balance(node: AccountNode) {
  const entries = Object.entries(node.balances ?? {}).filter(
    ([, val]) => Number.isFinite(Number(val)) && Number(val) !== 0,
  );
  if (entries.length === 0) return "";
  if (node.currency) {
    const matched = entries.find(
      ([c]) => c.toUpperCase() === node.currency?.toUpperCase(),
    );
    if (matched) return formatCurrency(Number(matched[1]), matched[0]);
  }
  return entries
    .slice(0, 2)
    .map(([c, v]) => formatCurrency(Number(v), c))
    .join(" · ");
}
</script>

<div class="flex min-h-0 flex-1 flex-col">
  <div class="flex flex-wrap items-center gap-2 border-b px-3 py-2">
    <SearchField bind:value={search} placeholder={m.finance_ui_account_tree_search_placeholder()} class="min-w-36 flex-1" />
    <Button size="sm" variant="ghost" disabled={Boolean(query)} onclick={() => { expanded = new Set(branchIds(accounts)); }}>
      {m.finance_ui_expand_all()}
    </Button>
    <Button size="sm" variant="ghost" disabled={Boolean(query)} onclick={() => { expanded = new Set(); }}>
      {m.finance_ui_collapse_all()}
    </Button>
  </div>

  <div class="min-h-0 flex-1 overflow-auto p-2">
    {#snippet branch(nodes: AccountNode[], nested: boolean)}
      <ul class={nested ? "ms-3 border-s border-border/60 ps-1.5" : ""}>
        {#each nodes as node (node.id)}
          {@const open = Boolean(query) || expanded.has(node.id)}
          {@const current = node.id === selectedAccountId}
          {@const name = l(node.name_ar, node.name) || m.finance_ui_account_fallback_name()}
          {@const amount = balance(node)}
          <li>
            <div class="flex items-center rounded-md {current ? 'bg-accent text-accent-foreground' : 'hover:bg-muted/50'}">
              {#if node.children.length}
                <Button size="icon-sm" variant="ghost" type="button" aria-label={name} aria-expanded={open}
                  class="size-6 shrink-0 text-muted-foreground" disabled={Boolean(query)} onclick={() => toggle(node.id)}>
                  <ChevronDown size={12} class={open ? "" : "-rotate-90 rtl:rotate-90"} />
                </Button>
              {:else}
                <span class="w-6 shrink-0" aria-hidden="true"></span>
              {/if}
              <Button type="button" variant="ghost" aria-current={current ? "true" : undefined}
                disabled={disabled} onclick={() => onSelectAccount(node)}
                class="h-7 min-w-0 flex-1 justify-start gap-1.5 px-1.5 text-start text-xs">
                {#if node.children.length}
                  {#if open}
                    <FolderOpen size={14} class="shrink-0 text-muted-foreground" aria-hidden="true" />
                  {:else}
                    <Folder size={14} class="shrink-0 text-muted-foreground" aria-hidden="true" />
                  {/if}
                {/if}
                <bdi class="shrink-0 text-[11px] text-muted-foreground tabular-nums">{node.code}</bdi>
                <span class="min-w-0 flex-1 truncate" title={name}>{name}</span>
                {#if !node.is_active}
                  <span class="shrink-0 text-xs text-muted-foreground">{m.finance_ui_inactive()}</span>
                {/if}
                {#if amount}
                  <bdi class="shrink-0 text-[11px] tabular-nums">{amount}</bdi>
                {/if}
              </Button>
            </div>
            {#if open && node.children.length}
              {@render branch(node.children, true)}
            {/if}
          </li>
        {/each}
      </ul>
    {/snippet}

    {#if filtered.length}
      {@render branch(filtered, false)}
    {:else}
      <p class="p-3 text-sm text-muted-foreground" role="status">
        {query ? m.finance_ui_no_accounts_match_search() : m.finance_ui_account_tree_empty()}
      </p>
    {/if}
  </div>
</div>
