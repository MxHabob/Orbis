<script lang="ts">
import * as m from "$lib/paraglide/messages";
import PhoneInput from "$lib/shared/components/phone-input.svelte";
import { BilingualNameFields } from "@orbis/ui/bilingual-name-fields";
import { Card, CardHeader, CardTitle, CardContent } from "@orbis/ui/card";
import { Input } from "@orbis/ui/input";
import {
  Select,
  SelectContent,
  SelectItem,
  SelectTrigger,
} from "@orbis/ui/select";
import CopyableInput from "$lib/shared/components/copyable-input.svelte";
import SettingsRow from "$lib/shared/components/settings-row.svelte";
import { suggestLocalTranslation } from "$lib/shared/translation/local-engine";

interface Props {
  fullName: string;
  fullNameAr: string;
  email: string;
  phone: string;
  nationalId: string;
  gender: string;
  birthDate: string;
  address: string;
  userId: string;
  isSavingDetails?: boolean;
}

let {
  fullName = $bindable(),
  fullNameAr = $bindable(),
  email,
  phone = $bindable(),
  nationalId = $bindable(),
  gender = $bindable(),
  birthDate = $bindable(),
  address = $bindable(),
  userId,
  isSavingDetails = false,
}: Props = $props();
</script>

<Card>
  <CardHeader>
    <CardTitle>{m.common_account_details_section()}</CardTitle>
  </CardHeader>
  <CardContent>
    <!-- Bilingual Full Name -->
    <SettingsRow
      title={m.common_col_name()}
      description={m.common_account_details_name_desc()}
      labelFor="full_name_ar"
      required
    >
      {#snippet children()}
        <div class="w-full min-w-0">
          <BilingualNameFields
            arId="full_name_ar"
            enId="full_name"
            arLabel={m.ui_copy_full_name_arabic_4871e6bf()}
            enLabel={m.common_word_fullname()}
            bind:arValue={fullNameAr}
            bind:enValue={fullName}
            kind="person-name"
            requestSuggestion={suggestLocalTranslation}
            enRequired
            disabled={isSavingDetails}
            loadingMessage={m.bilingual_entry_loading()}
            failureMessage={m.bilingual_entry_failure()}
          />
        </div>
      {/snippet}
    </SettingsRow>

    <!-- Email -->
    <SettingsRow title={m.common_word_email()} labelFor="account_email">
      {#snippet children()}
        <CopyableInput
          id="account_email"
          label={m.common_word_email()}
          value={email}
        />
      {/snippet}
    </SettingsRow>

    <!-- Phone -->
    <SettingsRow title={m.employees_phone()} labelFor="account_phone">
      {#snippet children()}
        <PhoneInput
          id="account_phone"
          bind:value={phone}
          disabled={isSavingDetails}
        />
      {/snippet}
    </SettingsRow>

    <!-- National ID -->
    <SettingsRow title={m.employees_national_id()} labelFor="account_national_id">
      {#snippet children()}
        <Input
          id="account_national_id"
          type="text"
          bind:value={nationalId}
          disabled={isSavingDetails}
          class="h-9 w-full bg-background"
        />
      {/snippet}
    </SettingsRow>

    <!-- Gender -->
    <SettingsRow title={m.employees_gender()} labelFor="account_gender">
      {#snippet children()}
        <Select
          type="single"
          value={gender}
          disabled={isSavingDetails}
          onValueChange={(v) => (gender = v ?? "")}
        >
          <SelectTrigger id="account_gender" class="h-9 w-full">
            {#if gender === "male"}
              {m.employees_gender_male()}
            {:else if gender === "female"}
              {m.employees_gender_female()}
            {:else}
              —
            {/if}
          </SelectTrigger>
          <SelectContent>
            <SelectItem value="male">{m.employees_gender_male()}</SelectItem>
            <SelectItem value="female">{m.employees_gender_female()}</SelectItem>
          </SelectContent>
        </Select>
      {/snippet}
    </SettingsRow>

    <!-- Birth Date -->
    <SettingsRow title={m.employees_birth_date()} labelFor="account_birth_date">
      {#snippet children()}
        <Input
          id="account_birth_date"
          type="date"
          bind:value={birthDate}
          disabled={isSavingDetails}
          class="h-9 w-full bg-background"
        />
      {/snippet}
    </SettingsRow>

    <!-- Address -->
    <SettingsRow title={m.employees_address()} labelFor="account_address">
      {#snippet children()}
        <Input
          id="account_address"
          type="text"
          bind:value={address}
          disabled={isSavingDetails}
          class="h-9 w-full bg-background"
        />
      {/snippet}
    </SettingsRow>

    <!-- User ID -->
    <SettingsRow
      title={m.common_account_details_userid()}
      description={m.common_account_details_userid_desc()}
      labelFor="user_id"
      last
    >
      {#snippet children()}
        <CopyableInput
          id="user_id"
          label={m.common_account_details_userid()}
          value={userId}
        />
      {/snippet}
    </SettingsRow>
  </CardContent>
</Card>
