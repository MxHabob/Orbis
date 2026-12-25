<script lang="ts">
import type {
  HTMLInputAttributes,
  HTMLInputTypeAttribute,
} from "svelte/elements";
import {
  cn,
  handleEditableShortcutsKeydown,
  type WithElementRef,
} from "../../../utils.js";

type InputType = Exclude<HTMLInputTypeAttribute, "file">;

type Props = WithElementRef<
  Omit<HTMLInputAttributes, "type"> &
    (
      | { type: "file"; files?: FileList }
      | { type?: InputType; files?: undefined }
    )
>;

let {
  ref = $bindable(null),
  value = $bindable(),
  type,
  dir,
  files = $bindable(),
  class: className,
  onkeydown,
  "data-slot": dataSlot = "input",
  ...restProps
}: Props = $props();

function handleKeyDown(
  e: KeyboardEvent & { currentTarget: EventTarget & HTMLInputElement },
) {
  onkeydown?.(e);
  handleEditableShortcutsKeydown(e, ref ?? e.currentTarget);
}

const resolvedDir = $derived(
  dir ??
    (type === "url" || type === "email" || type === "tel" ? "ltr" : undefined),
);
</script>

{#if type === "file"}
	<input
		bind:this={ref}
		data-slot={dataSlot}
		class={cn(
			"input-sunken dark:bg-input/30 disabled:bg-input/50 dark:disabled:bg-input/80 h-8 rounded-md px-2.5 py-1 text-sm file:h-6 file:text-sm file:font-medium file:text-foreground placeholder:text-muted-foreground w-full min-w-0 outline-none file:inline-flex file:border-0 file:bg-transparent disabled:pointer-events-none disabled:cursor-not-allowed disabled:opacity-50",
			className
		)}
		type="file"
		{dir}
		bind:files
		bind:value
		onkeydown={handleKeyDown}
		{...restProps}
	/>
{:else}
	<input
		bind:this={ref}
		data-slot={dataSlot}
		class={cn(
			"input-sunken dark:bg-input/30 disabled:bg-input/50 dark:disabled:bg-input/80 h-8 rounded-md px-2.5 py-1 text-sm file:h-6 file:text-sm file:font-medium file:text-foreground placeholder:text-muted-foreground w-full min-w-0 outline-none file:inline-flex file:border-0 file:bg-transparent disabled:pointer-events-none disabled:cursor-not-allowed disabled:opacity-50",
			className
		)}
		{type}
		dir={resolvedDir}
		bind:value
		onkeydown={handleKeyDown}
		{...restProps}
	/>
{/if}
