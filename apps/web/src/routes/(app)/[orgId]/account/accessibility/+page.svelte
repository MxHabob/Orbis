<script lang="ts">
import AccessibilitySettings from "$lib/features/settings/accessibility-settings.svelte";
import * as m from "$lib/paraglide/messages";
</script>

<svelte:head>
  <title>{m.appearance_accessibility_title()} | Orbis</title>
</svelte:head>

<AccessibilitySettings />
