<script lang="ts">
import { Select as SelectPrimitive } from "bits-ui";
import SelectPortal from "./select-portal.svelte";
import SelectScrollUpButton from "./select-scroll-up-button.svelte";
import SelectScrollDownButton from "./select-scroll-down-button.svelte";
import { cn, type WithoutChild } from "../../../utils.js";
import {
  useDirectionAwareSide,
  type PositionSide,
} from "../../../utils/direction.svelte.js";
import type { ComponentProps } from "svelte";
import type { WithoutChildrenOrChild } from "../../../utils.js";

let {
  ref = $bindable(null),
  class: className,
  sideOffset = 4,
  collisionPadding = 8,
  hideWhenDetached = true,
  side = "bottom",
  portalProps,
  children,
  preventScroll = true,
  ...restProps
}: Omit<WithoutChild<SelectPrimitive.ContentProps>, "side"> & {
  side?: PositionSide;
  portalProps?: WithoutChildrenOrChild<ComponentProps<typeof SelectPortal>>;
} = $props();

const resolvedSide = useDirectionAwareSide(() => side);
</script>

<SelectPortal {...portalProps}>
	<SelectPrimitive.Content
		bind:ref
		{sideOffset}
		{collisionPadding}
		{hideWhenDetached}
		side={resolvedSide()}
		{preventScroll}
		data-slot="select-content"
		class={cn(
			"bg-popover border text-popover-foreground data-open:animate-in data-closed:animate-out data-closed:fade-out-0 data-open:fade-in-0 min-w-36 rounded-lg shadow-md duration-75 relative isolate z-50 flex max-h-[min(var(--bits-select-content-available-height,100dvh),var(--orbis-overlay-max-height,100dvh))] flex-col overflow-hidden",
			className
		)}
		{...restProps}
	>
		<SelectScrollUpButton class="shrink-0" />
		<SelectPrimitive.Viewport
			class={cn(
				"min-h-0 w-full min-w-[var(--bits-select-anchor-width)] scroll-my-1 overscroll-contain"
			)}
		>
			{@render children?.()}
		</SelectPrimitive.Viewport>
		<SelectScrollDownButton class="shrink-0" />
	</SelectPrimitive.Content>
</SelectPortal>
