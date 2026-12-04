<!-- Margins standardized per UI fix (2026-11-30) -->
<script lang="ts">
import * as m from "$lib/paraglide/messages";
import { Input } from "@orbis/ui/input";
import { Card, CardHeader, CardTitle, CardContent } from "@orbis/ui/card";
import SettingsRow from "$lib/shared/components/settings-row.svelte";
import CopyableInput from "$lib/shared/components/copyable-input.svelte";
import { BilingualNameFields } from "@orbis/ui/bilingual-name-fields";
import { suggestLocalTranslation } from "$lib/shared/translation/local-engine";

interface Props {
  slug: string;
  code: string;
  name: string;
  nameAr: string;
  nameError?: string;
  organizationId: string;
  isSaving?: boolean;
}

let {
  slug,
  code = $bindable(),
  name = $bindable(),
  nameAr = $bindable(),
  nameError,
  organizationId,
  isSaving = false,
}: Props = $props();
</script>

<Card>
  <CardHeader>
    <CardTitle>{m.settings_general_section_info()}</CardTitle>
  </CardHeader>
  <CardContent>
    <!-- Organization Slug -->
    <SettingsRow
      title={m.settings_general_slug()}
      description={m.settings_general_slug_desc()}
      labelFor="org_slug"
    >
      {#snippet children()}
        <CopyableInput
          id="org_slug"
          label={m.settings_general_slug()}
          value={slug}
        />
      {/snippet}
    </SettingsRow>

    <SettingsRow
      title={m.settings_general_code()}
      description={m.settings_general_code_desc()}
      labelFor="org_code"
    >
      {#snippet children()}
        <Input
          id="org_code"
          type="text"
          bind:value={code}
          disabled={isSaving}
          class="h-9 w-full font-mono uppercase"
        />
      {/snippet}
    </SettingsRow>

    <SettingsRow
      title={m.settings_general_display_name()}
      description={m.settings_general_name_desc()}
      labelFor="org_name"
      required
    >
      {#snippet children()}
        <div class="w-full min-w-0">
          <BilingualNameFields
            arId="org_name_ar"
            enId="org_name"
            arLabel={m.settings_ui_organization_arabic_name()}
            enLabel={m.settings_general_display_name()}
            bind:arValue={nameAr}
            bind:enValue={name}
            enError={nameError}
            enPlaceholder={m.settings_general_name_placeholder()}
            kind="label"
            requestSuggestion={suggestLocalTranslation}
            enRequired
            disabled={isSaving}
            loadingMessage={m.bilingual_entry_loading()}
            failureMessage={m.bilingual_entry_failure()}
          />
        </div>
      {/snippet}
    </SettingsRow>

    <!-- Organization ID -->
    <SettingsRow
      title={m.settings_general_id()}
      description={m.settings_general_id_desc()}
      labelFor="organization_id"
      last
    >
      {#snippet children()}
        <CopyableInput
          id="organization_id"
          label={m.settings_general_id()}
          value={organizationId}
        />
      {/snippet}
    </SettingsRow>
  </CardContent>
</Card>
