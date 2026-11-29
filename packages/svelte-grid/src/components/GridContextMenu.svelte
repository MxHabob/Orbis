<script lang="ts">
import type { ContextMenuItem } from "../engine";

interface Props {
  x: number;
  y: number;
  items: ContextMenuItem[];
  onRun: (id: string, event: MouseEvent) => void;
}

let { x, y, items, onRun }: Props = $props();
</script>

<ul class="orbis-menu" style:left="{x}px" style:top="{y}px" role="menu">
  {#each items as item (item.id)}
    <li role="none">
      <button
        type="button"
        role="menuitem"
        class:danger={item.danger}
        disabled={item.disabled}
        onclick={(event) => onRun(item.id, event)}
      >
        {item.label}
      </button>
    </li>
  {/each}
</ul>
