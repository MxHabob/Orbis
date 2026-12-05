<script lang="ts">
import { extractErrorMessage, type TemplateDto } from "$lib/api";
import * as m from "$lib/paraglide/messages";
import { getLocale } from "$lib/paraglide/runtime";
import {
  createPublishTemplateMutation,
  createRevertTemplateVersionMutation,
  createTemplateVersionsQuery,
} from "$lib/features/templates/queries";
import { ClockRotateRight, Plus } from "@orbis/icons";
import { LoadingIndicator, toast } from "@orbis/ui";
import { Badge } from "@orbis/ui/badge";
import { Button } from "@orbis/ui/button";
import {
  Sheet,
  SheetContent,
  SheetDescription,
  SheetFooter,
  SheetHeader,
  SheetTitle,
} from "@orbis/ui/sheet";

let {
  open = $bindable(false),
  templateId,
  templateName = "",
  currentVersion = 1,
  publishedVersion = null,
  onreverted,
  onpublished,
}: {
  open?: boolean;
  templateId: string;
  templateName?: string;
  currentVersion?: number;
  publishedVersion?: number | null;
  onreverted?: (updated: TemplateDto) => void;
  onpublished?: (updated: TemplateDto) => void;
} = $props();

const versionsQuery = createTemplateVersionsQuery(() =>
  open ? templateId : "",
);
const revertMutation = createRevertTemplateVersionMutation();
const publishMutation = createPublishTemplateMutation();

const versions = $derived(
  [...(versionsQuery.data ?? [])].sort((a, b) => b.version - a.version),
);

function formatDateTime(value: string): string {
  try {
    return new Intl.DateTimeFormat(getLocale() === "ar" ? "ar-SA" : "en-US", {
      dateStyle: "medium",
      timeStyle: "short",
    }).format(new Date(value));
  } catch {
    return value;
  }
}

async function handleRestore(version: number) {
  try {
    const updated = await revertMutation.mutateAsync({
      id: templateId,
      version,
    });
    toast.success(m.template_versions_restored({ version }));
    onreverted?.(updated);
    open = false;
  } catch (err) {
    toast.error(extractErrorMessage(err));
  }
}

async function handlePublishNew() {
  try {
    const updated = await publishMutation.mutateAsync(templateId);
    toast.success(m.template_versions_published());
    onpublished?.(updated);
  } catch (err) {
    toast.error(extractErrorMessage(err));
  }
}
</script>

<Sheet bind:open>
  <SheetContent
    side="end"
    contentClass="data-[side=end]:w-[min(92vw,36rem)] data-[side=end]:sm:!max-w-xl"
    class="flex h-full flex-col gap-0 overflow-hidden p-0"
  >
    <SheetHeader class="shrink-0 border-b border-border/40 px-4 py-3 pe-12 text-start">
      <SheetTitle class="text-lg font-bold text-foreground">
        {m.template_versions_title()}
      </SheetTitle>
      {#if templateName}
        <SheetDescription class="truncate text-xs text-muted-foreground">
          {templateName}
        </SheetDescription>
      {/if}
    </SheetHeader>

    <div class="min-h-0 flex-1 overflow-y-auto p-4 scrollbar-hide space-y-2">
      {#if versionsQuery.isLoading}
        <div class="flex items-center justify-center py-10">
          <LoadingIndicator size={20} />
        </div>
      {:else if versions.length === 0}
        <div class="rounded-md border border-dashed border-border py-10 text-center text-xs text-muted-foreground">
          {m.template_versions_empty()}
        </div>
      {:else}
        {#each versions as ver (ver.id)}
          {@const isCurrent = ver.version === currentVersion}
          {@const isPublished = ver.version === publishedVersion}
          <div class="flex items-center justify-between gap-3 rounded-md border border-border bg-card px-3 py-2.5">
            <div class="min-w-0 flex-1 space-y-1">
              <div class="flex flex-wrap items-center gap-1.5">
                <Badge variant="outline" class="h-5 px-1.5 font-mono text-[11px]">
                  v{ver.version}
                </Badge>
                {#if isCurrent}
                  <Badge variant="secondary" class="h-5 px-1.5 text-[10px]">
                    {m.template_versions_current()}
                  </Badge>
                {/if}
                {#if isPublished}
                  <Badge class="h-5 px-1.5 text-[10px]">
                    {m.template_versions_published_badge()}
                  </Badge>
                {/if}
                <span class="text-[11px] text-muted-foreground">
                  {formatDateTime(ver.created_at)}
                </span>
              </div>
              {#if ver.change_summary}
                <p class="truncate text-xs text-muted-foreground">
                  {ver.change_summary}
                </p>
              {/if}
            </div>

            {#if !isCurrent}
              <Button
                variant="secondary"
                size="xs"
                class="h-7 px-2.5 text-[11px] shrink-0"
                disabled={revertMutation.isPending}
                onclick={() => handleRestore(ver.version)}
              >
                <ClockRotateRight size={13} class="me-1" />
                {m.template_versions_restore()}
              </Button>
            {/if}
          </div>
        {/each}
      {/if}
    </div>

    <SheetFooter class="shrink-0 border-t border-border/40 bg-card/50 px-4 py-3 flex-row items-center justify-between gap-2">
      <Button
        variant="default"
        size="sm"
        class="h-8 px-3 text-xs"
        disabled={publishMutation.isPending}
        onclick={handlePublishNew}
      >
        <Plus size={14} class="me-1" />
        {m.template_versions_publish_new()}
      </Button>
      <Button
        variant="outline"
        size="sm"
        class="h-8 px-3 text-xs"
        onclick={() => (open = false)}
      >
        {m.common_action_close()}
      </Button>
    </SheetFooter>
  </SheetContent>
</Sheet>
