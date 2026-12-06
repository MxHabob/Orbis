<!--
  @component PersonDetailsSheet
  Pure Sheet container for PersonForm, matching the system's Sheet + standalone Form architecture.
-->
<script lang="ts">
import * as Sheet from "@orbis/ui/sheet";
import PersonForm from "$lib/shared/components/person-form.svelte";
import type { PersonDto } from "$lib/api";

let {
  open = $bindable(false),
  personId,
  readonly = false,
  onSuccess,
}: {
  open?: boolean;
  personId: string | null | undefined;
  readonly?: boolean;
  onSuccess?: (person: PersonDto) => void;
} = $props();

function handleSuccess(person: PersonDto) {
  open = false;
  onSuccess?.(person);
}
</script>

<Sheet.Root bind:open>
  <Sheet.Content
    side="end"
    contentClass="data-[side=end]:sm:!max-w-xl"
    class="flex h-full w-full flex-col gap-0 overflow-hidden p-0"
  >
    {#if personId}
      {#key personId}
        <PersonForm
          {personId}
          {readonly}
          onSuccess={handleSuccess}
          onCancel={() => (open = false)}
        />
      {/key}
    {/if}
  </Sheet.Content>
</Sheet.Root>
