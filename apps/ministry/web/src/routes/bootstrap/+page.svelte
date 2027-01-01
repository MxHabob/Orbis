<script lang="ts">
import { goto } from "$app/navigation";
import * as m from "#lib/paraglide/messages";
import { getLocale, localizeHref } from "#lib/paraglide/runtime";
import { ministryApi } from "#lib/api/ministry";
import { authStore } from "#lib/stores/auth.svelte";
import { officeState } from "#lib/features/ministry/office-state.svelte";
import { suggestLocalTranslation } from "#lib/shared/translation/local-engine";
import SettingsRow from "#lib/shared/components/settings-row.svelte";
import { FormField, LoadingIndicator, toast } from "@orbis/ui";
import { BilingualNameFields } from "@orbis/ui/bilingual-name-fields";
import { Button } from "@orbis/ui/button";
import { Card, CardContent, CardHeader, CardTitle } from "@orbis/ui/card";
import { Input } from "@orbis/ui/input";
import {
  Select,
  SelectContent,
  SelectItem,
  SelectTrigger,
} from "@orbis/ui/select";
import { Check, Database, Logo } from "@orbis/icons";
import type { OfficeEntry } from "#lib/types";

let step = $state<1 | 2>(1);
let username = $state("");
let password = $state("");
let fullNameAr = $state("");
let fullNameEn = $state("");
let submitting = $state(false);

let catalog = $state<OfficeEntry[]>([]);
let selectedOfficeCode = $state("");
let listenPort = $state(3100);

const isAr = $derived(getLocale() === "ar");

const selectedOfficeLabel = $derived.by(() => {
  const entry = catalog.find((c) => c.code === selectedOfficeCode);
  if (!entry) return m.ministry_office_select_label();
  return isAr
    ? `${entry.region_ar} — ${entry.name_ar}`
    : `${entry.region_en} — ${entry.name}`;
});

async function handleCreateDirector(event: SubmitEvent) {
  event.preventDefault();
  submitting = true;
  try {
    const res = await ministryApi.bootstrap({
      username: username.trim(),
      password,
      full_name_ar: fullNameAr.trim() || username.trim(),
      full_name_en: fullNameEn.trim() || fullNameAr.trim() || username.trim(),
    });
    authStore.setSession(res.token, res.user);
    catalog = await ministryApi.listOfficeCatalog().catch(() => []);
    step = 2;
  } catch (err) {
    toast.error(err instanceof Error ? err.message : String(err));
  } finally {
    submitting = false;
  }
}

async function handleFinishOffice(event: SubmitEvent) {
  event.preventDefault();
  submitting = true;
  try {
    const entry = catalog.find((c) => c.code === selectedOfficeCode);
    if (entry) {
      await officeState.saveSettings({
        office_code: entry.code,
        office_name_ar: entry.name_ar,
        office_name: entry.name,
        listen_port: listenPort,
      });
    }
    await officeState.loadAll();
    await goto(localizeHref("/"));
  } catch (err) {
    toast.error(err instanceof Error ? err.message : String(err));
  } finally {
    submitting = false;
  }
}
</script>

<div class="h-full w-full overflow-y-auto bg-background">
  <div class="mx-auto flex w-full max-w-5xl flex-col gap-6 p-4 sm:p-6">
    <div class="flex items-center justify-between border-b border-border/60 pb-4">
      <div class="flex items-center gap-3">
        <div class="flex size-9 items-center justify-center rounded-lg bg-brand-purple-dark text-primary-foreground">
          <Logo class="size-5 text-primary-foreground" dotClass="fill-white" />
        </div>
        <div>
          <h1 class="text-lg font-bold text-foreground">
            {m.ministry_auth_bootstrap_title()}
          </h1>
        </div>
      </div>

      <div class="flex items-center gap-3">
        <Button
          variant="ghost"
          size="sm"
          class="h-7 px-2 gap-1.5 text-xs text-muted-foreground hover:text-foreground"
          href={localizeHref("/connection")}
        >
          <Database class="size-3.5" />
          <span>{m.setup_connection_page_title()}</span>
        </Button>
        <div class="flex items-center gap-1.5 text-xs text-muted-foreground">
          <span class:font-semibold={step === 1} class:text-foreground={step === 1}>1</span>
          <span>/</span>
          <span class:font-semibold={step === 2} class:text-foreground={step === 2}>2</span>
        </div>
      </div>
    </div>

    {#if step === 1}
      <Card>
        <CardHeader class="border-b border-border/60">
          <CardTitle class="text-base">{m.ministry_auth_bootstrap_title()}</CardTitle>
        </CardHeader>
        <CardContent class="p-6">
          <form onsubmit={handleCreateDirector} class="space-y-4">
            <BilingualNameFields
              arId="boot-name-ar"
              enId="boot-name-en"
              arLabel={m.ministry_auth_full_name_ar()}
              enLabel={m.ministry_auth_full_name_en()}
              bind:arValue={fullNameAr}
              bind:enValue={fullNameEn}
              kind="label"
              arRequired={true}
              requestSuggestion={suggestLocalTranslation}
              disabled={submitting}
              loadingMessage={m.bilingual_entry_loading()}
              failureMessage={m.bilingual_entry_failure()}
            />

            <div class="grid grid-cols-1 gap-4 sm:grid-cols-2">
              <FormField id="boot-user" label={m.ministry_auth_identifier()} required>
                {#snippet children()}
                  <Input
                    id="boot-user"
                    bind:value={username}
                    dir="ltr"
                    required
                    minlength={3}
                    class="h-9 text-xs"
                  />
                {/snippet}
              </FormField>

              <FormField id="boot-pass" label={m.ministry_auth_password()} required>
                {#snippet children()}
                  <Input
                    id="boot-pass"
                    type="password"
                    bind:value={password}
                    required
                    minlength={6}
                    class="h-9 text-xs"
                  />
                {/snippet}
              </FormField>
            </div>

            <div class="flex justify-end pt-2">
              <Button type="submit" variant="default" disabled={submitting}>
                {#if submitting}<LoadingIndicator size={15} />{/if}
                <span>{m.ministry_auth_bootstrap_btn()}</span>
              </Button>
            </div>
          </form>
        </CardContent>
      </Card>
    {:else}
      <Card>
        <CardHeader class="border-b border-border/60">
          <CardTitle class="text-base">{m.ministry_office_badge()}</CardTitle>
        </CardHeader>
        <CardContent class="p-0">
          <form onsubmit={handleFinishOffice}>
            <SettingsRow title={m.ministry_office_select_label()} labelFor="boot-office">
              {#snippet children()}
                <Select
                  type="single"
                  value={selectedOfficeCode}
                  onValueChange={(val) => (selectedOfficeCode = val)}
                >
                  <SelectTrigger id="boot-office" class="h-9 w-full text-xs">
                    {selectedOfficeLabel}
                  </SelectTrigger>
                  <SelectContent>
                    {#each catalog as entry (entry.code)}
                      <SelectItem value={entry.code}>
                        {isAr ? `${entry.region_ar} — ${entry.name_ar}` : `${entry.region_en} — ${entry.name}`}
                      </SelectItem>
                    {/each}
                  </SelectContent>
                </Select>
              {/snippet}
            </SettingsRow>

            <SettingsRow title={m.ministry_listen_port_label()} labelFor="boot-port" last>
              {#snippet children()}
                <Input
                  id="boot-port"
                  type="number"
                  bind:value={listenPort}
                  dir="ltr"
                  class="h-9 w-full max-w-44 font-mono text-xs"
                />
              {/snippet}
            </SettingsRow>

            <div class="flex justify-end gap-2 border-t border-border px-6 py-4">
              <Button type="button" variant="outline" size="sm" onclick={() => goto(localizeHref("/"))}>
                {m.common_action_cancel()}
              </Button>
              <Button type="submit" variant="default" size="sm" disabled={submitting}>
                {#if submitting}<LoadingIndicator size={14} />{:else}<Check size={14} />{/if}
                <span>{m.ministry_save_settings_btn()}</span>
              </Button>
            </div>
          </form>
        </CardContent>
      </Card>
    {/if}
  </div>
</div>
