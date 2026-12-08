<script lang="ts">
import type { SVGAttributes } from "svelte/elements";
import { cn } from "./utils";

interface Props extends SVGAttributes<SVGSVGElement> {
  class?: string;
  className?: string;
  size?: number | string;
  strokeWidth?: number | string;
}

let {
  class: klass = "",
  className = "",
  size,
  strokeWidth,
  ...restProps
}: Props = $props();
</script>

<svg
	xmlns="http://www.w3.org/2000/svg"
	viewBox="0 0 24 24"
	fill="none"
	stroke="currentColor"
	stroke-width={strokeWidth ?? '1.75'}
	width={size}
	height={size}
	class={cn(className || (size === undefined ? 'size-4' : ''), klass)}
	stroke-linecap="round"
	stroke-linejoin="round"
	aria-hidden="true"
	{...restProps}>
	<path d="M8.5 6.5V4.75A1.75 1.75 0 0 1 10.25 3h9A1.75 1.75 0 0 1 21 4.75v11A1.75 1.75 0 0 1 19.25 17.5h-1.75" />
	<rect x="3" y="6.5" width="14.5" height="14.5" rx="2" />
	<path d="M3 11h14.5" />
	<path d="M7 15.25h6.5" />
</svg>
