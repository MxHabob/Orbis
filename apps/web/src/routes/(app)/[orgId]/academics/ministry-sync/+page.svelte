<script lang="ts">
import { page } from "$app/state";
import { MinistrySyncWizard } from "#lib/features/academics";

const orgId = $derived(page.params.orgId ?? "");
</script>

<MinistrySyncWizard {orgId} />
