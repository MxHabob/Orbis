<!--
  @component AiCurriculum
  Curriculum Linking workspace for AI Center.
  Connects `/Curriculum` knowledge-base folders with academic calendars, terms,
  subjects, and uploaded textbooks/lesson plans for AI agent retrieval.
-->
<script lang="ts">
import * as m from "$lib/paraglide/messages";
import { l, formatDate } from "$lib/core/i18n";
import { api, extractErrorMessage, queryKeys } from "$lib/api";
import type { FolderDto } from "$lib/api/types";
import { createQuery, useQueryClient } from "@tanstack/svelte-query";
import {
  createacademicCalendarsQuery,
  createPeriodsQuery,
  createSubjectsQuery,
  createSectionsQuery,
} from "$lib/features/academics/queries";
import { Button } from "@orbis/ui/button";
import { Input } from "@orbis/ui/input";
import { Label } from "@orbis/ui/label";
import {
  Card,
  CardContent,
  CardDescription,
  CardHeader,
  CardTitle,
} from "@orbis/ui/card";
import {
  Dialog,
  DialogContent,
  DialogFooter,
  DialogHeader,
  DialogTitle,
} from "@orbis/ui/dialog";
import {
  Select,
  SelectContent,
  SelectItem,
  SelectTrigger,
} from "@orbis/ui/select";
import { LoadingIndicator, toast } from "@orbis/ui";
import EmptyState from "$lib/shared/components/empty-state.svelte";
import { confirmStore } from "$lib/stores";
import {
  BookOpen,
  Document,
  Folder,
  Plus,
  Trash,
  ArrowUpTray,
  Sparkles,
} from "@orbis/icons";

let { orgId }: { orgId: string } = $props();

const queryClient = useQueryClient();

const curriculumQuery = createQuery(() => ({
  queryKey: queryKeys.folder.curriculum(),
  queryFn: () => api.listCurriculumFolders(),
  enabled: !!orgId,
  staleTime: 60_000,
}));

const calendarsQuery = createacademicCalendarsQuery(() => orgId);
const periodsQuery = createPeriodsQuery(() => orgId);
const subjectsQuery = createSubjectsQuery(() => orgId);
const sectionsQuery = createSectionsQuery(() => orgId);

const folders = $derived(curriculumQuery.data ?? []);
const calendars = $derived(calendarsQuery.data ?? []);
const periods = $derived(periodsQuery.data ?? []);
const subjects = $derived(subjectsQuery.data ?? []);
const sections = $derived(sectionsQuery.data ?? []);

let selectedFolderId = $state<string | null>(null);
const selectedFolder = $derived(
  folders.find((f) => f.id === selectedFolderId) ?? folders[0] ?? null,
);

const contentsQuery = createQuery(() => ({
  queryKey: ["folder-contents", selectedFolder?.id ?? ""],
  queryFn: () => api.getFolderContents(selectedFolder!.id),
  enabled: !!selectedFolder?.id,
  staleTime: 30_000,
}));

const documents = $derived(contentsQuery.data?.documents ?? []);

// Create Curriculum Folder Dialog
let createOpen = $state(false);
let folderName = $state("");
let calendarId = $state("");
let termId = $state("");
let subjectId = $state("");
let sectionId = $state("");
let isCreating = $state(false);
let isUploading = $state(false);
let fileInput = $state<HTMLInputElement | null>(null);

const filteredPeriods = $derived(
  calendarId ? periods.filter((p) => p.year_id === calendarId) : periods,
);

function getMetadataString(folder: FolderDto, key: string): string | null {
  const meta = folder.metadata as Record<string, unknown> | null | undefined;
  const value = meta?.[key];
  return typeof value === "string" && value.trim() ? value : null;
}

async function handleCreateFolder() {
  const trimmed = folderName.trim();
  if (!trimmed) return;
  isCreating = true;
  try {
    const selectedSubject = subjects.find((s) => s.id === subjectId);
    const selectedSection = sections.find((s) => s.id === sectionId);
    const metadata: Record<string, unknown> = {
      ai_agent_accessible: true,
      knowledge_base: true,
    };
    if (selectedSubject) {
      metadata.subject_id = selectedSubject.id;
      metadata.subject_name =
        l(selectedSubject.name_ar, selectedSubject.name) ||
        selectedSubject.name;
    }
    if (selectedSection) {
      metadata.section_id = selectedSection.id;
      metadata.section_name =
        l(selectedSection.name_ar, selectedSection.name) ||
        selectedSection.name;
    }
    const created = await api.getOrCreateCurriculumFolder({
      name: trimmed,
      calendar_id: calendarId || undefined,
      term_id: termId || undefined,
      metadata,
    });
    await queryClient.invalidateQueries({
      queryKey: queryKeys.folder.curriculum(),
    });
    selectedFolderId = created.id;
    createOpen = false;
    folderName = "";
    subjectId = "";
    sectionId = "";
    toast.success(m.ai_center_curriculum_created());
  } catch (error) {
    toast.error(extractErrorMessage(error));
  } finally {
    isCreating = false;
  }
}

async function handleFileUpload(event: Event) {
  const input = event.currentTarget as HTMLInputElement;
  const file = input.files?.[0];
  input.value = "";
  if (!file || !selectedFolder) return;

  isUploading = true;
  try {
    await api.uploadFile({
      file,
      folder_id: selectedFolder.id,
      category: "curriculum",
      entity_type: "curriculum",
      entity_id: selectedFolder.id,
      calendar_id: selectedFolder.calendar_id ?? undefined,
      term_id: selectedFolder.term_id ?? undefined,
    });
    await queryClient.invalidateQueries({
      queryKey: ["folder-contents", selectedFolder.id],
    });
    toast.success(m.ai_center_curriculum_uploaded());
  } catch (error) {
    toast.error(extractErrorMessage(error));
  } finally {
    isUploading = false;
  }
}

async function handleDeleteFolder(folder: FolderDto) {
  const confirmed = await confirmStore.prompt({
    title: m.common_action_delete(),
    description: folder.name,
    confirmText: m.common_action_delete(),
    cancelText: m.common_action_cancel(),
    variant: "destructive",
  });
  if (!confirmed) return;

  try {
    await api.deleteFolder(folder.id);
    if (selectedFolderId === folder.id) selectedFolderId = null;
    await queryClient.invalidateQueries({
      queryKey: queryKeys.folder.curriculum(),
    });
    toast.success(m.ai_center_curriculum_deleted());
  } catch (error) {
    toast.error(extractErrorMessage(error));
  }
}

async function handleDeleteDocument(docId: string, docName: string) {
  const confirmed = await confirmStore.prompt({
    title: m.common_action_delete(),
    description: docName,
    confirmText: m.common_action_delete(),
    cancelText: m.common_action_cancel(),
    variant: "destructive",
  });
  if (!confirmed || !selectedFolder) return;

  try {
    await api.deleteDocument(docId);
    await queryClient.invalidateQueries({
      queryKey: ["folder-contents", selectedFolder.id],
    });
  } catch (error) {
    toast.error(extractErrorMessage(error));
  }
}
</script>

<div class="h-full w-full overflow-y-auto scrollbar-hide p-6 flex flex-col gap-5 font-sans text-start">
  {#if curriculumQuery.isPending}
    <div class="h-64 flex items-center justify-center">
      <LoadingIndicator size={20} />
    </div>
  {:else if folders.length === 0}
    <Card class="border-border/70">
      <CardContent class="p-10">
        <EmptyState
          title={m.ai_center_curriculum_empty()}
          description={m.ai_center_curriculum_empty_desc()}
          actionLabel={m.ai_center_curriculum_add()}
          onaction={() => (createOpen = true)}
        />
      </CardContent>
    </Card>
  {:else}
    <div class="grid grid-cols-1 lg:grid-cols-3 gap-5 flex-1 min-h-0">
      <!-- Curriculum Folders List -->
      <Card class="flex flex-col border-border/70">
        <CardHeader class="py-3.5 px-5 border-b border-border/40 flex flex-row items-center justify-between gap-2">
          <div class="flex items-center gap-2 min-w-0">
            <BookOpen size={15} class="text-primary shrink-0" />
            <CardTitle class="text-sm font-semibold truncate">{m.ai_center_overview_knowledge_title()}</CardTitle>
            <span class="text-xs font-mono text-muted-foreground">({folders.length})</span>
          </div>
          <Button size="sm" variant="outline" class="h-8 px-2.5 text-xs shrink-0" onclick={() => (createOpen = true)}>
            <Plus size={13} />
            <span>{m.ai_center_curriculum_add()}</span>
          </Button>
        </CardHeader>
        <CardContent class="p-3 flex flex-col gap-1.5 overflow-y-auto max-h-[520px]">
          {#each folders as folder (folder.id)}
            {@const isSelected = selectedFolder?.id === folder.id}
            {@const subjName = getMetadataString(folder, "subject_name")}
            {@const secName = getMetadataString(folder, "section_name")}
            <div
              class="group flex items-center justify-between gap-2 rounded-md border px-3 py-2.5 transition-colors {isSelected
                ? 'border-primary/50 bg-primary/5'
                : 'border-transparent hover:bg-muted/40'}"
            >
              <button
                type="button"
                onclick={() => (selectedFolderId = folder.id)}
                class="flex items-start gap-2.5 min-w-0 flex-1 text-start cursor-pointer"
              >
                <Folder size={16} class="text-primary shrink-0 mt-0.5" />
                <div class="min-w-0 flex-1">
                  <div class="text-sm font-medium text-foreground truncate">{folder.name}</div>
                  {#if subjName || secName}
                    <div class="text-[11px] text-muted-foreground truncate mt-0.5">
                      {[subjName, secName].filter(Boolean).join(" · ")}
                    </div>
                  {/if}
                </div>
              </button>
              <Button
                variant="ghost"
                size="icon-sm"
                class="h-7 w-7 opacity-0 group-hover:opacity-100 text-muted-foreground hover:text-destructive shrink-0"
                onclick={() => handleDeleteFolder(folder)}
                aria-label={m.common_action_delete()}
              >
                <Trash size={13} />
              </Button>
            </div>
          {/each}
        </CardContent>
      </Card>

      <!-- Folder Documents / Knowledge Files -->
      <Card class="lg:col-span-2 flex flex-col">
        {#if selectedFolder}
          <CardHeader class="py-4 px-5 border-b border-border/40 flex flex-row flex-wrap items-center justify-between gap-3">
            <div>
              <CardTitle class="text-sm font-semibold flex items-center gap-2">
                <Sparkles size={14} class="text-primary" />
                <span>{selectedFolder.name}</span>
              </CardTitle>
              <CardDescription class="text-xs font-mono mt-0.5">{selectedFolder.path}</CardDescription>
            </div>
            <div class="flex items-center gap-2">
              <Button
                variant="outline"
                size="sm"
                disabled={isUploading}
                onclick={() => fileInput?.click()}
              >
                {#if isUploading}
                  <LoadingIndicator size={13} />
                {:else}
                  <ArrowUpTray size={13} />
                {/if}
                <span>{m.ai_center_curriculum_upload()}</span>
              </Button>
            </div>
          </CardHeader>

          <CardContent class="p-5 flex-1">
            {#if contentsQuery.isPending}
              <div class="h-40 flex items-center justify-center">
                <LoadingIndicator size={18} />
              </div>
            {:else if documents.length === 0}
              <div class="h-44 flex flex-col items-center justify-center gap-2 text-center border border-dashed border-border rounded-md p-6">
                <Document size={22} class="text-muted-foreground" />
                <p class="text-sm text-muted-foreground">{m.ai_center_curriculum_no_files()}</p>
                <Button variant="outline" size="sm" onclick={() => fileInput?.click()}>
                  <ArrowUpTray size={13} />
                  <span>{m.ai_center_curriculum_upload()}</span>
                </Button>
              </div>
            {:else}
              <div class="divide-y divide-border border border-border rounded-md overflow-hidden">
                {#each documents as doc (doc.id)}
                  <div class="flex items-center justify-between gap-3 px-4 py-3 hover:bg-muted/20 transition-colors">
                    <div class="flex items-center gap-3 min-w-0">
                      <Document size={16} class="text-primary shrink-0" />
                      <div class="min-w-0">
                        <p class="text-sm font-medium text-foreground truncate">{doc.name || doc.file_path}</p>
                        <p class="text-[11px] font-mono text-muted-foreground">
                          {doc.extension || doc.mime_type || "file"} · {doc.created_at ? formatDate(new Date(doc.created_at), "date") : ""}
                        </p>
                      </div>
                    </div>
                    <Button
                      variant="ghost"
                      size="icon-sm"
                      class="h-7 w-7 text-muted-foreground hover:text-destructive shrink-0"
                      onclick={() => handleDeleteDocument(doc.id, doc.name || doc.file_path || "")}
                      aria-label={m.common_action_delete()}
                    >
                      <Trash size={13} />
                    </Button>
                  </div>
                {/each}
              </div>
            {/if}
          </CardContent>
        {:else}
          <CardContent class="p-10 flex items-center justify-center text-sm text-muted-foreground">
            {m.ai_center_curriculum_select_prompt()}
          </CardContent>
        {/if}
      </Card>
    </div>
  {/if}
</div>

<input bind:this={fileInput} type="file" class="hidden" onchange={handleFileUpload} />

<Dialog bind:open={createOpen}>
  <DialogContent class="max-w-md text-start font-sans">
    <form
      onsubmit={(e) => {
        e.preventDefault();
        void handleCreateFolder();
      }}
      class="flex flex-col gap-4"
    >
      <DialogHeader>
        <DialogTitle class="flex items-center gap-2">
          <BookOpen size={16} class="text-primary" />
          <span>{m.ai_center_curriculum_add()}</span>
        </DialogTitle>
      </DialogHeader>

      <div class="flex flex-col gap-3">
        <div class="flex flex-col gap-1.5">
          <Label for="curriculum-folder-name">{m.ai_center_curriculum_folder_name()}</Label>
          <Input
            id="curriculum-folder-name"
            bind:value={folderName}
            placeholder={m.ai_center_curriculum_folder_placeholder()}
            required
            disabled={isCreating}
          />
        </div>

        <div class="grid grid-cols-1 sm:grid-cols-2 gap-3">
          <div class="flex flex-col gap-1.5">
            <Label>{m.common_form_year()}</Label>
            <Select type="single" bind:value={calendarId}>
              <SelectTrigger class="w-full">
                {calendars.find((c) => c.id === calendarId)
                  ? l(
                      calendars.find((c) => c.id === calendarId)?.name_ar,
                      calendars.find((c) => c.id === calendarId)?.name,
                    )
                  : "—"}
              </SelectTrigger>
              <SelectContent>
                {#each calendars as cal (cal.id)}
                  <SelectItem value={cal.id}>{l(cal.name_ar, cal.name)}</SelectItem>
                {/each}
              </SelectContent>
            </Select>
          </div>

          <div class="flex flex-col gap-1.5">
            <Label>{m.common_lesson_label_period()}</Label>
            <Select type="single" bind:value={termId}>
              <SelectTrigger class="w-full">
                {filteredPeriods.find((p) => p.id === termId)
                  ? l(
                      filteredPeriods.find((p) => p.id === termId)?.name_ar,
                      filteredPeriods.find((p) => p.id === termId)?.name,
                    )
                  : "—"}
              </SelectTrigger>
              <SelectContent>
                {#each filteredPeriods as period (period.id)}
                  <SelectItem value={period.id}>{l(period.name_ar, period.name)}</SelectItem>
                {/each}
              </SelectContent>
            </Select>
          </div>
        </div>

        <div class="grid grid-cols-1 sm:grid-cols-2 gap-3">
          <div class="flex flex-col gap-1.5">
            <Label>{m.common_search_group_subjects()}</Label>
            <Select type="single" bind:value={subjectId}>
              <SelectTrigger class="w-full">
                {subjects.find((s) => s.id === subjectId)
                  ? l(
                      subjects.find((s) => s.id === subjectId)?.name_ar,
                      subjects.find((s) => s.id === subjectId)?.name,
                    )
                  : "—"}
              </SelectTrigger>
              <SelectContent>
                {#each subjects as sub (sub.id)}
                  <SelectItem value={sub.id}>{l(sub.name_ar, sub.name)}</SelectItem>
                {/each}
              </SelectContent>
            </Select>
          </div>

          <div class="flex flex-col gap-1.5">
            <Label>{m.common_search_group_classes()}</Label>
            <Select type="single" bind:value={sectionId}>
              <SelectTrigger class="w-full">
                {sections.find((s) => s.id === sectionId)
                  ? l(
                      sections.find((s) => s.id === sectionId)?.name_ar,
                      sections.find((s) => s.id === sectionId)?.name,
                    )
                  : "—"}
              </SelectTrigger>
              <SelectContent>
                {#each sections as sec (sec.id)}
                  <SelectItem value={sec.id}>{l(sec.name_ar, sec.name)}</SelectItem>
                {/each}
              </SelectContent>
            </Select>
          </div>
        </div>
      </div>

      <DialogFooter class="border-t border-border pt-4 mt-2">
        <Button type="button" variant="ghost" size="sm" onclick={() => (createOpen = false)} disabled={isCreating}>
          {m.common_action_cancel()}
        </Button>
        <Button type="submit" variant="lime" size="sm" class="font-bold" disabled={!folderName.trim() || isCreating}>
          {#if isCreating}<LoadingIndicator size={13} />{/if}
          <span>{m.common_action_save()}</span>
        </Button>
      </DialogFooter>
    </form>
  </DialogContent>
</Dialog>
