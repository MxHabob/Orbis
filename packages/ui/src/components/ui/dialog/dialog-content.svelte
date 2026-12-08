<script lang="ts">
import { Dialog as DialogPrimitive } from "bits-ui";
import { AdjustmentsHorizontal, XMark } from "@orbis/icons";
import { Button } from "../button/index.js";
import { cn, type WithoutChildrenOrChild } from "../../../utils.js";
import * as Dialog from "./index.js";
import type { Snippet } from "svelte";

let {
  ref = $bindable(null),
  class: className,
  overlayClass,
  portalProps,
  children,
  showCloseButton = true,
  ...restProps
}: WithoutChildrenOrChild<DialogPrimitive.ContentProps> & {
  overlayClass?: string;
  portalProps?: WithoutChildrenOrChild<DialogPrimitive.PortalProps>;
  children: Snippet;
  showCloseButton?: boolean;
} = $props();
</script>

<DialogPrimitive.Portal {...portalProps}>
	<Dialog.Overlay class={overlayClass} />
	<DialogPrimitive.Content
		bind:ref
		data-slot="dialog-content"
		class={cn(
			"fixed top-1/2 left-1/2 z-50 flex w-[min(32rem,calc(100dvw-2rem))] max-w-[calc(100dvw-2rem)] min-w-0 max-h-[90dvh] -translate-x-1/2 -translate-y-1/2 flex-col gap-4 overflow-y-auto rounded-[10px] border border-border/80 bg-background p-4 text-sm text-foreground outline-none box-border data-open:animate-in data-open:fade-in-0 data-open:zoom-in-95 data-closed:animate-out data-closed:fade-out-0 data-closed:zoom-out-95 duration-100",
			className
		)}
		{...restProps}
	>
		{@render children?.()}
		{#if showCloseButton}
			<DialogPrimitive.Close data-slot="dialog-close">
				{#snippet child({ props })}
					<Button variant="ghost" class="absolute top-4 inset-e-4" size="icon-sm" {...props}>
						<XMark />
						<span class="sr-only">Close</span>
					</Button>
				{/snippet}
			</DialogPrimitive.Close>
		{/if}
	</DialogPrimitive.Content>
</DialogPrimitive.Portal>
