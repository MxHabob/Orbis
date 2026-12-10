<script lang="ts">
import type { Component, Snippet } from "svelte";
import { ChevronDown } from "@orbis/icons";
import { Button, type ButtonSize, type ButtonVariant } from "@orbis/ui/button";
import {
  DropdownMenu,
  DropdownMenuContent,
  DropdownMenuItem,
  DropdownMenuSeparator,
  DropdownMenuSub,
  DropdownMenuSubContent,
  DropdownMenuSubTrigger,
  DropdownMenuTrigger,
} from "@orbis/ui/dropdown-menu";

interface SplitActionBase {
  id: string;
  label: string;
  icon?: Component<{ class?: string }>;
  badge?: string;
  destructive?: boolean;
  disabled?: boolean;
  separatorBefore?: boolean;
}

export interface SplitActionItem extends SplitActionBase {
  onSelect: () => void;
}

export type SplitActionMenuItem =
  | SplitActionItem
  | (SplitActionBase & {
      items: SplitActionItem[];
    });

let {
  label,
  menuLabel,
  icon,
  actions,
  onprimary,
  primary,
  variant = "default",
  size = "sm",
  disabled = false,
}: {
  label: string;
  menuLabel: string;
  icon?: Component<{ class?: string }>;
  actions: SplitActionMenuItem[];
  onprimary?: () => void;
  primary?: Snippet;
  variant?: ButtonVariant;
  size?: ButtonSize;
  disabled?: boolean;
} = $props();
</script>

<div class="inline-flex items-center">
  {#if primary}
    {@render primary()}
  {:else}
    <Button
      {size}
      {variant}
      class="rounded-e-none gap-1.5"
      {disabled}
      onclick={() => onprimary?.()}
    >
      {#if icon}
        {@const Icon = icon}
        <Icon class="size-4" />
      {/if}
      <span>{label}</span>
    </Button>
  {/if}

  <DropdownMenu>
    <DropdownMenuTrigger class="outline-none">
      {#snippet child({ props })}
        <Button
          {...props}
          {size}
          {variant}
          class="rounded-s-none border-s {variant === 'outline' ? 'border-border' : 'border-primary-foreground/20'} px-2"
          {disabled}
          aria-label={menuLabel}
        >
          <ChevronDown class="size-4" />
        </Button>
      {/snippet}
    </DropdownMenuTrigger>
    <DropdownMenuContent align="end" class="min-w-48">
      {#each actions as action (action.id)}
        {#if action.separatorBefore}
          <DropdownMenuSeparator />
        {/if}
        {#if "items" in action}
          <DropdownMenuSub>
            <DropdownMenuSubTrigger disabled={action.disabled} class="gap-2">
              {@render actionLabel(action)}
            </DropdownMenuSubTrigger>
            <DropdownMenuSubContent class="min-w-48">
              {#each action.items as item (item.id)}
                {#if item.separatorBefore}<DropdownMenuSeparator />{/if}
                {@render actionItem(item)}
              {/each}
            </DropdownMenuSubContent>
          </DropdownMenuSub>
        {:else}
          {@render actionItem(action)}
        {/if}
      {/each}
    </DropdownMenuContent>
  </DropdownMenu>
</div>


{#snippet actionLabel(action: SplitActionBase)}
  {#if action.icon}
    {@const Icon = action.icon}
    <Icon class="size-4 shrink-0 text-muted-foreground" />
  {/if}
  <span>{action.label}</span>
  {#if action.badge}
    <span class="ms-auto rounded-full bg-muted px-1.5 py-0.5 text-[10px] text-muted-foreground">
      {action.badge}
    </span>
  {/if}
{/snippet}

{#snippet actionItem(action: SplitActionItem)}
  <DropdownMenuItem
    disabled={action.disabled}
    class="gap-2 text-sm {action.destructive ? 'text-destructive focus:text-destructive' : ''}"
    onclick={action.onSelect}
  >
    {@render actionLabel(action)}
  </DropdownMenuItem>
{/snippet}
