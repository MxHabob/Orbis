<script lang="ts">
import * as m from "$lib/paraglide/messages";
import { onMount } from "svelte";
import { goto } from "$app/navigation";
import { page } from "$app/state";
import { localizeHref } from "$lib/paraglide/runtime";

import {
  api,
  type PublicIdentityProviderDto,
  type UserIdentityDto,
} from "$lib/api";
import { authStore } from "$lib/stores";
import { Button } from "@orbis/ui/button";
import { Badge } from "@orbis/ui/badge";
import { Label } from "@orbis/ui/label";
import { toast } from "@orbis/ui";
import { ArrowForward, LinkSlash } from "@orbis/icons";
import { Card, CardHeader, CardTitle, CardContent } from "@orbis/ui/card";
import SettingsRow from "$lib/shared/components/settings-row.svelte";

interface Props {
  identities?: UserIdentityDto[];
  unlinkingProvider?: string | null;
  onUnlink?: (provider: string) => void | Promise<void>;
  onRefresh?: () => void;
}

let {
  identities = [],
  unlinkingProvider = null,
  onUnlink,
  onRefresh,
}: Props = $props();

interface ProviderDescriptor {
  id: "google" | "microsoft" | "oidc";
  title: string;
  description: string;
  connectLabel: string;
  linkedDescription: (email: string) => string;
}

const PROVIDER_ROWS: ProviderDescriptor[] = [
  {
    id: "google",
    title: m.common_account_identities_google_title(),
    description: m.common_account_identities_google_desc(),
    connectLabel: m.common_account_identities_connect_google(),
    linkedDescription: (email) =>
      m.common_account_identities_google_linked_desc({ email }),
  },
  {
    id: "microsoft",
    title: m.common_account_identities_microsoft_title(),
    description: m.common_account_identities_microsoft_desc(),
    connectLabel: m.common_account_identities_connect_microsoft(),
    linkedDescription: (email) =>
      m.common_account_identities_microsoft_linked_desc({ email }),
  },
  {
    id: "oidc",
    title: m.auth_ui_oidc_title(),
    description: m.auth_ui_oidc_description(),
    connectLabel: m.auth_ui_oidc_connect_sso(),
    linkedDescription: (email) => m.auth_ui_oidc_linked_description({ email }),
  },
];

let linkingProvider = $state<string | null>(null);
let publicProviders = $state<PublicIdentityProviderDto[]>([]);

const orgId = $derived(page.params.orgId || authStore.orgId || "");
const integrationsUrl = $derived(
  orgId ? `/${orgId}/ai-center/integrations` : "/",
);

onMount(async () => {
  try {
    publicProviders = await api.listPublicIdentityProviders();
  } catch {
    publicProviders = [];
  }
});

function findLinkedIdentity(providerId: string): UserIdentityDto | undefined {
  return identities.find(
    (item) => item.provider.toLowerCase() === providerId.toLowerCase(),
  );
}

function findPublicConfig(
  providerId: string,
): PublicIdentityProviderDto | undefined {
  return publicProviders.find(
    (item) => item.id.toLowerCase() === providerId.toLowerCase(),
  );
}

async function handleLinkProvider(provider: string) {
  linkingProvider = provider;
  try {
    const authUrl = `/login/${provider}?mode=link`;
    await goto(localizeHref(authUrl));
  } catch (err: any) {
    toast.error(
      err?.message || m.auth_ui_identity_connect_failed({ provider }),
    );
  } finally {
    linkingProvider = null;
  }
}

async function handleDisconnectProvider(provider: string) {
  if (onUnlink) {
    await onUnlink(provider);
    return;
  }
  await api.unlinkMyIdentity(provider);
  toast.success(m.common_account_identities_disconnect_success());
  onRefresh?.();
}
</script>

<Card>
  <CardHeader>
    <CardTitle>{m.common_account_identities_section()}</CardTitle>
    {#if orgId}
      <div class="flex items-center gap-2 shrink-0 ms-auto">
        <a
          href={localizeHref(integrationsUrl)}
          class="inline-flex items-center gap-1.5 text-xs text-muted-foreground hover:text-foreground transition-colors font-medium"
        >
          <span>{m.common_account_identities_configure_in_integrations()}</span>
          <ArrowForward class="w-3 h-3" />
        </a>
      </div>
    {/if}
  </CardHeader>
  <CardContent>
    {#each PROVIDER_ROWS as row, index (row.id)}
      {@const linked = findLinkedIdentity(row.id)}
      {@const orgProvider = findPublicConfig(row.id)}
      {@const isLinked = Boolean(linked)}
      {@const isOrgEnabled = Boolean(orgProvider?.enabled)}
      {@const displayEmail =
        linked?.email || linked?.provider_user_id || row.title}
      <SettingsRow
        description={isLinked ? row.linkedDescription(displayEmail) : row.description}
        last={index === PROVIDER_ROWS.length - 1}
      >
        {#snippet headerSlot()}
          <div class="flex items-center gap-2">
            {#if row.id === "google"}
              <svg class="w-4 h-4 shrink-0" viewBox="0 0 24 24" aria-hidden="true">
                <path fill="#4285F4" d="M22.56 12.25c0-.78-.07-1.53-.2-2.25H12v4.26h5.92c-.26 1.37-1.04 2.53-2.21 3.31v2.77h3.57c2.08-1.92 3.28-4.74 3.28-8.09z" />
                <path fill="#34A853" d="M12 23c2.97 0 5.46-.98 7.28-2.66l-3.57-2.77c-.98.66-2.23 1.06-3.71 1.06-2.86 0-5.29-1.93-6.16-4.53H2.18v2.84C3.99 20.53 7.7 23 12 23z" />
                <path fill="#FBBC05" d="M5.84 14.09c-.22-.66-.35-1.36-.35-2.09s.13-1.43.35-2.09V7.06H2.18C1.43 8.55 1 10.22 1 12s.43 3.45 1.18 4.94l2.85-2.22.81-.63z" />
                <path fill="#EA4335" d="M12 5.38c1.62 0 3.06.56 4.21 1.64l3.15-3.15C17.45 2.09 14.97 1 12 1 7.7 1 3.99 3.47 2.18 7.06l3.66 2.84c.87-2.6 3.3-4.52 6.16-4.52z" />
              </svg>
            {:else if row.id === "microsoft"}
              <svg class="w-4 h-4 shrink-0" viewBox="0 0 24 24" aria-hidden="true">
                <path fill="#F25022" d="M1 1h10v10H1z" />
                <path fill="#00A4EF" d="M1 13h10v10H1z" />
                <path fill="#7FBA00" d="M13 1h10v10H13z" />
                <path fill="#FFB900" d="M13 13h10v10H13z" />
              </svg>
            {:else}
              <span class="flex w-4 h-4 shrink-0 items-center justify-center rounded bg-primary/15 text-[10px] font-bold text-primary">
                {(orgProvider?.display_name || "S").charAt(0)}
              </span>
            {/if}
            <Label class="text-xs font-semibold text-foreground">
              {orgProvider?.display_name || row.title}
            </Label>
            {#if isLinked}
              <Badge variant="default" class="text-[10px] font-medium py-0 px-2 bg-emerald-500/15 text-emerald-600 dark:text-emerald-400 border border-emerald-500/20">
                {m.common_account_identities_connected()}
              </Badge>
            {:else if isOrgEnabled}
              <Badge variant="secondary" class="text-[10px] font-normal py-0 px-2 text-muted-foreground border">
                {m.common_account_identities_org_enabled()}
              </Badge>
            {/if}
          </div>
        {/snippet}

        {#snippet children()}
          {#if isLinked}
            <Button
              type="button"
              variant="outline"
              size="sm"
              disabled={unlinkingProvider === row.id}
              class="h-9 px-4 text-xs font-medium text-destructive hover:bg-destructive/10 hover:text-destructive hover:border-destructive/30"
              onclick={() => handleDisconnectProvider(row.id)}
            >
              <LinkSlash class="w-3.5 h-3.5 me-1.5" />
              <span>{m.common_account_identities_disconnect()}</span>
            </Button>
          {:else}
            <Button
              type="button"
              variant="outline"
              size="sm"
              disabled={linkingProvider === row.id || (!isOrgEnabled && row.id === "oidc")}
              class="h-9 px-4 text-xs font-semibold gap-2"
              onclick={() => handleLinkProvider(row.id)}
            >
              <span>
                {linkingProvider === row.id
                  ? m.common_account_identities_connecting()
                  : row.connectLabel}
              </span>
            </Button>
          {/if}
        {/snippet}
      </SettingsRow>
    {/each}
  </CardContent>
</Card>
