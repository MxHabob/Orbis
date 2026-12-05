<script lang="ts">
import * as m from "$lib/paraglide/messages";
import { goto } from "$app/navigation";
import { Button } from "@orbis/ui/button";
import { Badge } from "@orbis/ui/badge";
import { Skeleton } from "@orbis/ui/skeleton";
import {
  Card,
  CardHeader,
  CardTitle,
  CardContent,
  CardFooter,
} from "@orbis/ui/card";
import {
  ArchiveBox,
  CheckCircle,
  Clipboard,
  ClockRotateRight,
  DocumentPage,
  Pencil,
  Plus,
  Refresh,
  Trash,
} from "@orbis/icons";

import { l } from "$lib/core/i18n";
import TemplateVersionsSheet from "./template-versions-sheet.svelte";

interface Props {
  templates: any[];
  loading: boolean;
  orgId: string;
  onconfirmdelete: (id: string) => void;
  onpublish: (id: string) => void;
  onarchive: (id: string) => void;
  onrestore: (id: string) => void;
  onSetDefault: (id: string) => void;
  onduplicate?: (template: any) => void;
  oncreatenew: () => void;
}

let {
  templates,
  loading,
  orgId,
  onconfirmdelete,
  onpublish,
  onarchive,
  onrestore,
  onSetDefault,
  onduplicate,
  oncreatenew,
}: Props = $props();

let isVersionsOpen = $state(false);
let versionsTarget = $state<{
  id: string;
  name: string;
  version: number;
  publishedVersion: number | null;
} | null>(null);

function localizeDocType(docType: string | undefined): string {
  const key = (docType ?? "").toUpperCase();
  const map: Record<string, () => string> = {
    CERTIFICATE: m.template_doc_certificate,
    TERM_CERTIFICATE: m.template_doc_term_certificate,
    ANNUAL_CERTIFICATE: m.template_doc_annual_certificate,
    MONTHLY_REPORT: m.template_ds_academic_monthly_kashf,
    REPORT: m.template_doc_report,
    TRANSCRIPT: m.template_doc_transcript,
    ID_CARD: m.template_doc_id_card,
    EXAM_CARD: m.template_doc_seating,
    EXAM_REGISTER: m.template_ds_exam_seating_plan,
    EXAM_CONTROL: m.template_ds_exam_control_sheets,
    ORGANIZATIONAL_SIGN: m.template_ds_org_door_signs,
    RECEIPT: m.template_doc_receipt,
    STATEMENT: m.template_ds_finance_account_statement,
    FINANCE_REPORT: m.template_ds_finance_fee_collection,
    ACCOUNTING_REPORT: m.template_ds_finance_accounting_report,
  };
  return map[key]?.() ?? docType ?? "";
}

function getPageCount(template: any): number {
  try {
    const raw = template.document_json ?? template.documentJson;
    if (typeof raw === "string" && raw.trim().startsWith("{")) {
      const parsed = JSON.parse(raw);
      if (Array.isArray(parsed?.pages) && parsed.pages.length > 0) {
        return parsed.pages.length;
      }
    }
  } catch {
    // ignore invalid json
  }
  return 1;
}
</script>

{#if loading}
  <div class="grid grid-cols-[repeat(auto-fill,minmax(280px,1fr))] gap-5">
    {#each Array(6) as _}
      <Card class="flex flex-col h-full bg-card/40 border-border/40 rounded-2xl min-w-0">
        <CardHeader class="p-4 pb-2">
          <div class="flex items-start justify-between gap-3">
            <Skeleton class="h-5 w-1/2 rounded" />
            <Skeleton class="h-5 w-16 rounded" />
          </div>
        </CardHeader>
        
        <CardContent class="flex-grow px-4 pb-4 flex flex-col gap-3">
          <Skeleton class="h-4 w-full rounded mt-1" />
          <Skeleton class="h-4 w-3/4 rounded" />
          
          <div class="mt-auto pt-1 flex items-center gap-1.5">
            <Skeleton class="h-5 w-14 rounded" />
            <Skeleton class="h-5 w-20 rounded" />
            <Skeleton class="h-5 w-10 rounded" />
            <Skeleton class="h-3 w-6 rounded ms-auto" />
          </div>
        </CardContent>

        <CardFooter
          class="p-3 border-t border-border/40 bg-muted/10 flex flex-wrap items-center justify-between gap-2"
          onclick={(e: MouseEvent) => e.stopPropagation()}
        >
          <Skeleton class="h-7 w-7 rounded-md shrink-0" />
          <div class="flex flex-wrap items-center gap-1.5 min-w-0">
            <Skeleton class="h-7 w-7 rounded-md shrink-0" />
            <Skeleton class="h-7 w-24 rounded-md shrink-0" />
            <Skeleton class="h-7 w-7 rounded-md shrink-0" />
          </div>
        </CardFooter>
      </Card>
    {/each}
  </div>
{:else if templates.length === 0}
  <div class="flex flex-col items-center justify-center py-20 px-4 bg-card/20 border border-border/40 border-dashed rounded-[2rem] gap-5 mx-auto w-full max-w-3xl my-8">
    <div class="h-16 w-16 bg-muted/30 rounded-2xl flex items-center justify-center text-muted-foreground">
      <DocumentPage size={32} strokeWidth={1.5} />
    </div>
    <div class="text-center flex flex-col gap-1.5">
      <h3 class="text-base font-bold text-foreground">{m.settings_templates_empty()}</h3>
      <p class="text-sm text-muted-foreground">{m.settings_templates_empty_desc()}</p>
    </div>
    <Button variant="outline" size="sm" class="mt-2 h-9 border-border/40 hover:bg-muted/50 font-medium" onclick={oncreatenew}>
      <Plus size={16} class="me-2" strokeWidth={2} />
      {m.settings_templates_create_btn()}
    </Button>
  </div>
{:else}
  <div class="grid grid-cols-[repeat(auto-fill,minmax(280px,1fr))] gap-5 text-start">
    {#each templates as template (template.id)}
      <Card
        class="flex flex-col h-full min-w-0 cursor-pointer transition-all hover:border-primary/50 hover:shadow-sm"
        role="link"
        tabindex={0}
        onclick={() => goto(`/${orgId}/templates/${template.id}`)}
        onkeydown={(e: KeyboardEvent) => {
          if (e.key === "Enter" || e.key === " ") {
            e.preventDefault();
            goto(`/${orgId}/templates/${template.id}`);
          }
        }}
      >
        <CardHeader class="p-4 pb-2">
          <div class="flex items-start justify-between gap-3">
            <CardTitle class="text-sm font-bold text-foreground line-clamp-1 leading-snug" title={l(template.nameAr ?? template.name_ar, template.name)}>
              {l(template.nameAr ?? template.name_ar, template.name)}
            </CardTitle>
            <Badge variant={template.status === 'published' ? 'success' : (template.status === 'archived' ? 'outline' : 'secondary')} class="shrink-0 h-5 px-1.5 text-[10px] leading-none">
              {template.status === 'published' ? m.common_phase_active() : (template.status === 'archived' ? m.common_year_status_archived() : m.common_status_draft())}
            </Badge>
          </div>
          {#if template.status === "published" && template.is_default}
            <Badge variant="outline" class="w-fit h-5 px-1.5 text-[10px] leading-none">
              {m.settings_templates_default_badge()}
            </Badge>
          {/if}
        </CardHeader>
        
        <CardContent class="grow px-4 pb-4 flex flex-col gap-3">
          <p class="text-xs text-muted-foreground line-clamp-2 leading-relaxed">
            {l(template.description_ar, template.description) || m.settings_templates_no_description()}
          </p>
          
          <div class="mt-auto pt-1 flex flex-wrap items-center gap-1.5">
            <Badge variant="secondary" class="h-5 px-1.5 text-[10px] bg-muted/50 font-normal hover:bg-muted/50">{localizeDocType(template.documentType ?? template.document_type)}</Badge>
            {#if getPageCount(template) > 1}
              <Badge variant="outline" class="h-5 px-1.5 text-[10px] font-normal">{m.template_pages_count({ count: getPageCount(template) })}</Badge>
            {/if}
            <Badge variant="secondary" class="h-5 px-1.5 text-[10px] bg-muted/50 font-normal hover:bg-muted/50">{template.entityType ?? template.entity_type}</Badge>
            <Badge variant="secondary" class="h-5 px-1.5 text-[10px] bg-muted/50 font-normal hover:bg-muted/50">{template.pageSize ?? template.page_size}</Badge>
            <button
              type="button"
              class="ms-auto inline-flex items-center gap-1 rounded px-1.5 py-0.5 text-[10px] font-mono text-muted-foreground hover:bg-muted hover:text-foreground transition-colors cursor-pointer"
              title={m.template_versions_title()}
              onclick={(e: MouseEvent) => {
                e.stopPropagation();
                versionsTarget = {
                  id: template.id,
                  name: String(l(template.name_ar, template.name) || template.name || ""),
                  version: Number(template.version) || 1,
                  publishedVersion: template.published_version ?? template.publishedVersion ?? null,
                };
                isVersionsOpen = true;
              }}
            >
              <ClockRotateRight size={10} />
              <span>v{template.version}</span>
            </button>
          </div>
        </CardContent>

        <CardFooter
          class="p-3 border-t border-border/40 bg-muted/10 flex flex-wrap items-center justify-between gap-2"
          onclick={(e: MouseEvent) => e.stopPropagation()}
        >
          <Button
            variant="destructive"
            size="icon-xs"
            class="h-7 w-7 rounded-md shrink-0 cursor-pointer"
            onclick={() => onconfirmdelete(template.id)}
            title={m.common_action_delete()}
          >
            <Trash size={13} />
          </Button>
          
          <div class="flex flex-wrap items-center gap-1.5 min-w-0">
            {#if onduplicate}
              <Button
                variant="outline"
                size="icon-xs"
                class="h-7 w-7 rounded-md shrink-0 cursor-pointer"
                onclick={() => onduplicate(template)}
                title={m.template_card_duplicate()}
              >
                <Clipboard size={13} />
              </Button>
            {/if}
            <Button
              variant="outline"
              size="icon-xs"
              class="h-7 w-7 rounded-md shrink-0 cursor-pointer"
              href={`/${orgId}/templates/${template.id}`}
              title={m.common_action_edit_simple()}
            >
              <Pencil size={13} />
            </Button>

            {#if template.status === 'published'}
              {#if !template.is_default}
                <Button
                  variant="outline"
                  size="xs"
                  class="h-7 px-2 text-xs rounded-md cursor-pointer whitespace-nowrap shrink-0"
                  onclick={() => onSetDefault(template.id)}
                  title={m.settings_templates_action_set_default()}
                >
                  {m.settings_templates_action_set_default()}
                </Button>
              {/if}
              <Button
                variant="outline"
                size="icon-xs"
                class="h-7 w-7 rounded-md shrink-0 cursor-pointer"
                onclick={() => onarchive(template.id)}
                title={m.settings_templates_action_archive()}
              >
                <ArchiveBox size={13} />
              </Button>
            {:else}
              {#if template.status === 'archived'}
                <Button
                  variant="outline"
                  size="icon-xs"
                  class="h-7 w-7 rounded-md shrink-0 cursor-pointer"
                  onclick={() => onrestore(template.id)}
                  title={m.common_titlebar_restore()}
                >
                  <Refresh size={13} />
                </Button>
              {:else}
                <Button
                  variant="default"
                  size="xs"
                  class="h-7 px-2.5 rounded-md font-medium shrink-0 cursor-pointer"
                  onclick={() => onpublish(template.id)}
                >
                  <CheckCircle size={13} class="me-1.5" />
                  {m.settings_templates_action_publish()}
                </Button>
              {/if}
            {/if}
          </div>
        </CardFooter>
      </Card>
    {/each}
  </div>
{/if}

{#if versionsTarget}
  <TemplateVersionsSheet
    bind:open={isVersionsOpen}
    templateId={versionsTarget.id}
    templateName={versionsTarget.name}
    currentVersion={versionsTarget.version}
    publishedVersion={versionsTarget.publishedVersion}
  />
{/if}
