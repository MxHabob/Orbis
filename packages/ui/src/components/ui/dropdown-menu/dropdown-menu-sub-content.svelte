<script lang="ts">
import { DropdownMenu as DropdownMenuPrimitive } from "bits-ui";
import DropdownMenuPortal from "./dropdown-menu-portal.svelte";
import { cn } from "../../../utils.js";
import {
  useDirectionAwareSide,
  type PositionSide,
} from "../../../utils/direction.svelte.js";

let {
  ref = $bindable(null),
  class: className,
  side = "inline-end",
  collisionPadding = 8,
  hideWhenDetached = true,
  ...restProps
}: Omit<DropdownMenuPrimitive.SubContentProps, "side"> & {
  side?: PositionSide;
} = $props();

const resolvedSide = useDirectionAwareSide(() => side);
</script>

<DropdownMenuPortal>
	<DropdownMenuPrimitive.SubContent
		bind:ref
		data-slot="dropdown-menu-sub-content"
		side={resolvedSide()}
		{collisionPadding}
		{hideWhenDetached}
		class={cn("bg-popover border text-popover-foreground text-start data-open:animate-in data-closed:animate-out data-closed:fade-out-0 data-open:fade-in-0 min-w-[96px] rounded-lg p-1 shadow-lg duration-75 z-50 w-auto max-h-[min(var(--bits-menu-content-available-height,100dvh),var(--orbis-overlay-max-height,100dvh))] overflow-x-hidden overflow-y-auto overscroll-contain", className)}
		{...restProps}
	/>
</DropdownMenuPortal>
