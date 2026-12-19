<!--
  @component OrbisBrandMark
  Displays the Orbis logo alongside the "Orbis ERP" wordmark.
  Part of the mark transitions to the organization's brand color on hover,
  and double-clicking opens AboutDialog.
-->
<script lang="ts">
import { Logo } from "@orbis/icons";
import { AboutDialog } from "#lib/features/system";
import { orgContext } from "#lib/stores";

let {
  size = 52,
  class: className = "",
}: {
  size?: number;
  class?: string;
} = $props();

let isAboutOpen = $state(false);
const orgColor = $derived(orgContext.primaryColor || "var(--primary)");
</script>

<div
  class="group inline-flex items-center gap-3.5 text-foreground select-none cursor-pointer {className}"
  style="--brand-hover-color: {orgColor};"
  dir="ltr"
  role="button"
  tabindex="-1"
  ondblclick={() => (isAboutOpen = true)}
>
  <Logo
    {size}
    class="shrink-0"
    dotClass="fill-[#A821D9] transition-colors duration-300 group-hover:fill-[var(--brand-hover-color)]"
  />
  <span class="text-2xl font-semibold tracking-tight">
    Orbis
    <span class="text-muted-foreground transition-colors duration-300 group-hover:text-[var(--brand-hover-color)]">
      ERP
    </span>
  </span>
</div>

<AboutDialog bind:open={isAboutOpen} />
