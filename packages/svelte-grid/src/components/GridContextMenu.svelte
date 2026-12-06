<script lang="ts">
import type { ContextMenuItem } from "../engine";

type MarkScope = "cell" | "row" | "column";
type MarkColor = "yellow" | "green" | "blue" | "rose";

interface Props {
  x: number;
  y: number;
  items: ContextMenuItem[];
  arabic?: boolean;
  onRun: (id: string, event: MouseEvent) => void;
  onMark?: (scope: MarkScope, color: MarkColor | null) => void;
}

let { x, y, items, arabic = false, onRun, onMark }: Props = $props();

const colors: { id: MarkColor; label: string }[] = $derived([
  { id: "yellow", label: arabic ? "أصفر" : "Yellow" },
  { id: "green", label: arabic ? "أخضر" : "Green" },
  { id: "blue", label: arabic ? "أزرق" : "Blue" },
  { id: "rose", label: arabic ? "أحمر" : "Red" },
]);

const scopes: { id: MarkScope; label: string }[] = $derived([
  { id: "cell", label: arabic ? "تلوين الخلية" : "Mark Cell" },
  { id: "row", label: arabic ? "تلوين الصف" : "Mark Row" },
  { id: "column", label: arabic ? "تلوين العمود" : "Mark Column" },
]);
</script>

<ul class="orbis-menu" style:left="{x}px" style:top="{y}px" role="menu">
  {#if onMark}
    <li class="orbis-menu-marks" role="none">
      {#each scopes as scope (scope.id)}
        <div class="orbis-menu-mark-row">
          <span>{scope.label}</span>
          <div class="orbis-menu-swatches">
            {#each colors as color (color.id)}
              <button
                type="button"
                class="orbis-menu-swatch is-{color.id}"
                aria-label={`${scope.label}: ${color.label}`}
                title={color.label}
                onclick={() => onMark(scope.id, color.id)}
              ></button>
            {/each}
            <button
              type="button"
              class="orbis-menu-swatch"
              aria-label={arabic ? "مسح التلوين" : "Clear highlight"}
              title={arabic ? "مسح التلوين" : "Clear highlight"}
              onclick={() => onMark(scope.id, null)}
            >
              ×
            </button>
          </div>
        </div>
      {/each}
    </li>
  {/if}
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
