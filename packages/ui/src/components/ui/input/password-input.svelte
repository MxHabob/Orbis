<script lang="ts">
import type { HTMLInputAttributes } from "svelte/elements";
import { Eye, EyeSlash } from "@orbis/icons";
import { Button } from "../button/index.js";
import Input from "./input.svelte";
import { cn, type WithElementRef } from "../../../utils.js";

type Props = WithElementRef<
  Omit<HTMLInputAttributes, "type" | "files"> & {
    visible?: boolean;
    showLabel?: string;
    hideLabel?: string;
    buttonClass?: string;
  }
>;

let {
  ref = $bindable(null),
  value = $bindable(),
  visible = $bindable(false),
  showLabel = "Show password",
  hideLabel = "Hide password",
  class: className,
  buttonClass,
  disabled,
  ...restProps
}: Props = $props();
</script>

<div class="flex items-center gap-2 w-full min-w-0">
  <Input
    bind:ref
    bind:value
    type={visible ? "text" : "password"}
    {disabled}
    class={cn("flex-1", className)}
    {...restProps}
  />
  <Button
    type="button"
    variant="outline"
    size="icon"
    tabindex={-1}
    {disabled}
    class={cn(
      "h-8 w-8 shrink-0 text-muted-foreground hover:text-foreground cursor-pointer",
      buttonClass,
    )}
    onclick={() => (visible = !visible)}
    aria-label={visible ? hideLabel : showLabel}
  >
    {#if visible}
      <EyeSlash size={15} strokeWidth={2} />
    {:else}
      <Eye size={15} strokeWidth={2} />
    {/if}
  </Button>
</div>
