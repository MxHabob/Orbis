<script lang="ts">
import * as m from "#lib/paraglide/messages";
import { createQuery } from "@tanstack/svelte-query";
import { api } from "#lib/api";
import { Badge } from "@orbis/ui/badge";
import { Card, CardContent } from "@orbis/ui/card";
import { Calendar, Sparkles } from "@orbis/icons";
import ReleaseMarkdown from "#lib/features/system/release-markdown.svelte";
import EmptyState from "#lib/shared/components/empty-state.svelte";
import { formatDate as formatOrgDate } from "#lib/core/i18n";
import { createChangelogQuery } from "#lib/features/auth/queries";

const appInfoQuery = createQuery(() => ({
  queryKey: ["system", "app-info"] as const,
  queryFn: () => api.systemGetAppInfo(),
  staleTime: 30 * 60 * 1000,
}));
const changelogQuery = createChangelogQuery();

const appInfo = $derived(appInfoQuery.data ?? null);
const latestRelease = $derived.by(() => {
  const releases = changelogQuery.data ?? [];
  return releases.find((release) => release.is_latest) ?? releases[0] ?? null;
});
const isLoading = $derived(appInfoQuery.isPending && changelogQuery.isPending);
const displayName = $derived(appInfo?.name || "Orbis");
const displayVersion = $derived(
  latestRelease?.version || appInfo?.version || "",
);

function formatDate(value?: string) {
  if (!value) return null;
  const date = new Date(value);
  return Number.isNaN(date.getTime()) ? null : formatOrgDate(date, "date");
}
</script>

<section class="mx-auto w-full max-w-4xl">
  <Card>
    <CardContent class="p-6 sm:p-8 space-y-6">
      <div class="flex flex-wrap items-center justify-between gap-3 border-b border-border/50 pb-4">
        <div class="flex flex-wrap items-center gap-2.5">
          <h1 class="text-xl font-bold tracking-tight text-foreground">{displayName}</h1>
          {#if displayVersion}
            <Badge variant="outline" class="border-primary/40 bg-primary/5 font-mono text-primary">
              v{displayVersion}
            </Badge>
          {/if}
        </div>
        {#if latestRelease}
          {@const publishedDate = formatDate(latestRelease.published_at)}
          {#if publishedDate}
            <span class="flex items-center gap-1.5 text-xs text-muted-foreground">
              <Calendar size={12} />{publishedDate}
            </span>
          {/if}
        {/if}
      </div>

      {#if isLoading}
        <p class="animate-pulse text-sm text-muted-foreground">{m.ui_changelog_loading_release_changelog()}</p>
      {:else if latestRelease?.body?.trim()}
        <ReleaseMarkdown markdown={latestRelease.body} />
      {:else if latestRelease}
        <p class="text-sm text-muted-foreground">
          {m.ui_changelog_no_release_notes()}
        </p>
      {:else}
        <EmptyState
          icon={Sparkles}
          title={m.ui_onboarding_intro_no_releases()}
          description={m.ui_changelog_no_release_notes()}
          class="py-10"
        />
      {/if}
    </CardContent>
  </Card>
</section>
