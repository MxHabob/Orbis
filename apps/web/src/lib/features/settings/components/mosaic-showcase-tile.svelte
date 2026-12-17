<!-- @component Compact, icon-free mosaic tile with 3D tactile card hover and color-shifting empty tiles. -->
<script lang="ts">
export type MosaicTone = "neutral" | "primary" | "info" | "success" | "warning";

interface Props {
  kind?: "content" | "spacer";
  tone?: MosaicTone;
  moduleLabel?: string;
  title?: string;
  subtitle?: string;
  statusLabel?: string;
  active?: boolean;
}

let {
  kind = "content",
  tone = "primary",
  moduleLabel = "",
  title = "",
  subtitle = "",
  statusLabel = "",
  active = false,
}: Props = $props();

const spacerToneClasses: Record<MosaicTone, string> = {
  neutral: "bg-muted/45 hover:bg-primary/75",
  primary: "bg-muted/45 hover:bg-primary/80",
  info: "bg-muted/45 hover:bg-info/80",
  success: "bg-muted/45 hover:bg-success/80",
  warning: "bg-muted/45 hover:bg-warning/80",
};

const cardTactileClasses: Record<MosaicTone, string> = {
  neutral:
    "hover:border-border-hover hover:shadow-[0_3px_0_0_var(--border)] active:shadow-[0_0_0_0_var(--border)]",
  primary:
    "hover:border-primary/60 hover:shadow-[0_3px_0_0_var(--primary)] active:shadow-[0_0_0_0_var(--primary)]",
  info: "hover:border-info/60 hover:shadow-[0_3px_0_0_var(--info)] active:shadow-[0_0_0_0_var(--info)]",
  success:
    "hover:border-success/60 hover:shadow-[0_3px_0_0_var(--success)] active:shadow-[0_0_0_0_var(--success)]",
  warning:
    "hover:border-warning/60 hover:shadow-[0_3px_0_0_var(--warning)] active:shadow-[0_0_0_0_var(--warning)]",
};

const titleHoverClasses: Record<MosaicTone, string> = {
  neutral: "group-hover:text-foreground",
  primary: "group-hover:text-primary",
  info: "group-hover:text-info",
  success: "group-hover:text-success",
  warning: "group-hover:text-warning",
};
</script>

{#if kind === "spacer"}
  <div
    aria-hidden="true"
    class="hidden h-28 transition-colors duration-150 lg:block {spacerToneClasses[tone]}"
  ></div>
{:else}
  <article
    class="group relative flex h-28 flex-col justify-between border border-transparent bg-card p-3.5 transition-[transform,box-shadow,border-color,background-color] duration-100 ease-out hover:z-10 hover:-translate-y-0.5 active:translate-y-px {cardTactileClasses[tone]}"
  >
    <div class="min-w-0 space-y-1">
      <h2 class="truncate text-xs font-semibold text-foreground transition-colors {titleHoverClasses[tone]}">
        {moduleLabel} / {title}
      </h2>
      <p class="truncate text-xs text-muted-foreground">
        {subtitle}
      </p>
    </div>

    <span class="text-[11px] {active ? 'font-medium text-foreground/80' : 'text-muted-foreground/75'}">
      {statusLabel}
    </span>
  </article>
{/if}
