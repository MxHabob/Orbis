<script lang="ts">
import { goto } from "$app/navigation";
import * as m from "#lib/paraglide/messages";
import { getLocale, localizeHref } from "#lib/paraglide/runtime";
import {
  getApiBaseUrl,
  getConnectionMode,
  ministryApi,
  setApiBaseUrl,
  setConnectionMode,
  type ConnectionMode,
} from "#lib/api/ministry";
import { authStore } from "#lib/stores/auth.svelte";
import { LoadingIndicator, toast } from "@orbis/ui";
import { Button } from "@orbis/ui/button";
import { Card, CardContent, CardHeader, CardTitle } from "@orbis/ui/card";
import { Input } from "@orbis/ui/input";
import SettingsRow from "#lib/shared/components/settings-row.svelte";
import {
  ArrowLeft,
  ArrowRight,
  ChartBar,
  CheckCircle,
  Computer,
  GlobeAlt,
  InfoCircle,
} from "@orbis/icons";

const isRTL = $derived(getLocale().startsWith("ar"));

let mode = $state<ConnectionMode>(getConnectionMode());
let serverUrl = $state(getApiBaseUrl());
let testing = $state(false);
let submitting = $state(false);
let formError = $state<string | null>(null);
let healthOk = $state<boolean | null>(null);

async function checkHealth() {
  const target = mode === "local" ? "http://127.0.0.1:3100" : serverUrl;
  testing = true;
  formError = null;
  healthOk = null;
  try {
    await ministryApi.testHealth(target);
    healthOk = true;
    toast.success(m.ministry_connection_test_ok());
  } catch (err) {
    healthOk = false;
    formError = err instanceof Error ? err.message : String(err);
  } finally {
    testing = false;
  }
}

async function handleConnect(event: SubmitEvent) {
  event.preventDefault();
  formError = null;
  if (
    mode === "remote" &&
    !serverUrl.trim().startsWith("http://") &&
    !serverUrl.trim().startsWith("https://")
  ) {
    formError = m.setup_connection_server_url_label();
    return;
  }

  submitting = true;
  try {
    setConnectionMode(mode);
    if (mode === "remote") {
      setApiBaseUrl(serverUrl);
    }
    toast.success(m.ui_copy_connection_settings_saved_successfully_bb97a224());
    await authStore.init();
    await goto(localizeHref("/"));
  } catch (err) {
    formError = err instanceof Error ? err.message : String(err);
  } finally {
    submitting = false;
  }
}
</script>

<div class="flex h-full w-full flex-col gap-6 overflow-y-auto p-4 sm:p-6">
  <form onsubmit={handleConnect} class="flex w-full flex-col gap-6">
    <Card>
      <CardHeader>
        <CardTitle>{m.setup_connection_title()}</CardTitle>
      </CardHeader>
      <CardContent class="p-0">
        <div role="group" aria-label={m.setup_connection_mode_title()}>
          <button
            type="button"
            aria-pressed={mode === "local"}
            class="flex w-full items-center gap-4 border-t border-border px-6 py-4 text-start transition-colors hover:bg-muted/30 focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-inset focus-visible:ring-ring"
            onclick={() => {
              mode = "local";
              formError = null;
              healthOk = null;
            }}
          >
            <span class="flex size-9 shrink-0 items-center justify-center rounded-md bg-muted text-muted-foreground">
              <Computer size={16} />
            </span>
            <span class="flex min-w-0 flex-1 flex-col gap-1">
              <span class="text-xs font-semibold text-foreground">{m.ministry_connection_mode_local()}</span>
              <span class="text-[11px] leading-relaxed text-muted-foreground">{m.ministry_connection_mode_local_desc()}</span>
            </span>
            {#if mode === "local"}
              <CheckCircle class="size-4 shrink-0 text-primary" />
            {/if}
          </button>

          <button
            type="button"
            aria-pressed={mode === "remote"}
            class="flex w-full items-center gap-4 border-y border-border px-6 py-4 text-start transition-colors hover:bg-muted/30 focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-inset focus-visible:ring-ring"
            onclick={() => {
              mode = "remote";
              formError = null;
              healthOk = null;
            }}
          >
            <span class="flex size-9 shrink-0 items-center justify-center rounded-md bg-muted text-muted-foreground">
              <GlobeAlt size={16} />
            </span>
            <span class="flex min-w-0 flex-1 flex-col gap-1">
              <span class="text-xs font-semibold text-foreground">{m.ministry_connection_mode_remote()}</span>
              <span class="text-[11px] leading-relaxed text-muted-foreground">{m.ministry_connection_mode_remote_desc()}</span>
            </span>
            {#if mode === "remote"}
              <CheckCircle class="size-4 shrink-0 text-primary" />
            {/if}
          </button>
        </div>
      </CardContent>
    </Card>

    <Card>
      <CardHeader>
        <CardTitle>{m.setup_connection_configuration_title()}</CardTitle>
      </CardHeader>
      <CardContent class="p-0">
        {#if formError}
          <div class="mx-6 mt-5 flex items-center gap-2.5 rounded-md border border-destructive/30 bg-destructive/10 p-3 text-sm text-destructive" role="alert">
            <InfoCircle class="size-4 shrink-0" />
            <span>{formError}</span>
          </div>
        {/if}

        {#if mode === "remote"}
          <SettingsRow
            title={m.setup_connection_server_url_label()}
            description={m.setup_connection_server_url_description()}
            labelFor="serverUrl"
            required
            last={healthOk === null}
          >
            {#snippet children()}
              <div class="flex w-full gap-2">
                <Input
                  id="serverUrl"
                  type="url"
                  bind:value={serverUrl}
                  disabled={submitting}
                  class="h-9 min-w-0 flex-1 bg-background font-mono"
                  placeholder="https://ministry.example.gov"
                />
                <Button
                  type="button"
                  variant="outline"
                  size="sm"
                  class="h-9 shrink-0"
                  onclick={checkHealth}
                  disabled={testing || !serverUrl.trim()}
                >
                  {#if testing}
                    <LoadingIndicator class="size-3.5" size={14} />
                  {:else}
                    <ChartBar class="size-3.5" />
                  {/if}
                  <span>{m.setup_connection_test_btn()}</span>
                </Button>
              </div>
            {/snippet}
          </SettingsRow>
        {:else}
          <SettingsRow
            title={m.ministry_connection_mode_local()}
            description={m.ministry_connection_mode_local_desc()}
            last
          >
            {#snippet children()}
              <Button
                type="button"
                variant="outline"
                size="sm"
                class="h-9 shrink-0"
                onclick={checkHealth}
                disabled={testing}
              >
                {#if testing}
                  <LoadingIndicator class="size-3.5" size={14} />
                {:else}
                  <ChartBar class="size-3.5" />
                {/if}
                <span>{m.setup_connection_test_btn()}</span>
              </Button>
            {/snippet}
          </SettingsRow>
        {/if}

        <div class="flex justify-end gap-2 border-t border-border px-6 py-4">
          <Button type="submit" variant="default" class="min-w-40" disabled={submitting}>
            {#if submitting}
              <LoadingIndicator class="size-4" size={16} />
              <span>{m.setup_connection_connecting()}</span>
            {:else}
              <span>{m.setup_connection_connect_btn()}</span>
              {#if isRTL}
                <ArrowLeft class="size-4" />
              {:else}
                <ArrowRight class="size-4" />
              {/if}
            {/if}
          </Button>
        </div>
      </CardContent>
    </Card>
  </form>
</div>
