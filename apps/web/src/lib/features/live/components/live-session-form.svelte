<script lang="ts">
import { untrack } from "svelte";
import { z } from "zod";
import * as m from "#lib/paraglide/messages";
import { api } from "#lib/api";
import SectionSelect from "#lib/features/academics/components/section-select.svelte";
import SubjectSelect from "#lib/features/academics/components/subject-select.svelte";
import {
  createAllSectionSubjectsQuery,
  createSubjectsQuery,
} from "#lib/features/academics/queries";
import type {
  LiveProvider,
  LiveSessionDto,
  StudentMediaMode,
} from "#lib/api/domains/live";
import { FormController } from "#lib/shared/forms/form-controller.svelte";
import { suggestLocalTranslation } from "#lib/shared/translation/local-engine";
import { FormField, toast } from "@orbis/ui";
import { BilingualNameFields } from "@orbis/ui/bilingual-name-fields";
import { Button } from "@orbis/ui/button";
import { Input } from "@orbis/ui/input";
import {
  Select,
  SelectContent,
  SelectItem,
  SelectTrigger,
} from "@orbis/ui/select";
import { SheetHeader, SheetTitle } from "@orbis/ui/sheet";

function parseStudentMediaMode(settingsJson?: string | null): StudentMediaMode {
  if (!settingsJson) return "listen_only";
  try {
    const parsed = JSON.parse(settingsJson) as {
      student_media_mode?: string;
    };
    if (
      parsed.student_media_mode === "audio_only" ||
      parsed.student_media_mode === "audio_video"
    ) {
      return parsed.student_media_mode;
    }
  } catch {
    // ignore invalid JSON
  }
  return "listen_only";
}

function toDatetimeLocalValue(iso?: string | null): string {
  if (!iso) return "";
  const d = new Date(iso);
  if (Number.isNaN(d.getTime())) return "";
  const pad = (n: number) => String(n).padStart(2, "0");
  return `${d.getFullYear()}-${pad(d.getMonth() + 1)}-${pad(d.getDate())}T${pad(d.getHours())}:${pad(d.getMinutes())}`;
}

const liveSessionSchema = z
  .object({
    title: z.string().trim().optional(),
    title_ar: z.string().trim().optional(),
    provider: z.enum([
      "livekit",
      "external_zoom",
      "external_meet",
      "external_jitsi",
      "external_url",
    ]),
    external_join_url: z.string().trim().optional(),
    section_subject_id: z.string().optional(),
    student_media_mode: z.enum(["listen_only", "audio_only", "audio_video"]),
    scheduled_start_at: z.string().optional(),
  })
  .refine((d) => Boolean(d.title?.trim() || d.title_ar?.trim()), {
    path: ["title_ar"],
    message: m.live_title_required(),
  })
  .refine(
    (d) => {
      if (d.provider === "livekit") return true;
      const url = d.external_join_url?.trim() ?? "";
      return url.startsWith("https://") || url.startsWith("http://");
    },
    {
      path: ["external_join_url"],
      message: m.live_external_url_placeholder(),
    },
  );

type LiveSessionDraft = {
  title: string;
  title_ar: string;
  provider: LiveProvider;
  external_join_url: string;
  section_subject_id: string;
  student_media_mode: StudentMediaMode;
  scheduled_start_at: string;
};

let {
  orgId,
  session = null,
  onSuccess,
  onCancel,
}: {
  orgId: string;
  session?: LiveSessionDto | null;
  onSuccess: () => void;
  onCancel: () => void;
} = $props();

const isEdit = $derived(Boolean(session?.id));

const allSectionSubjectsQuery = createAllSectionSubjectsQuery(() => orgId);
const allSubjectsQuery = createSubjectsQuery(() => orgId);

const allSectionSubjects = $derived(allSectionSubjectsQuery.data ?? []);
const allSubjects = $derived(allSubjectsQuery.data ?? []);

let selectedSectionId = $state(
  untrack(() => {
    if (!session?.section_subject_id) return "";
    return (
      allSectionSubjects.find((ss) => ss.id === session.section_subject_id)
        ?.section_id ?? ""
    );
  }),
);
let selectedSubjectId = $state(
  untrack(() => {
    if (!session?.section_subject_id) return "";
    return (
      allSectionSubjects.find((ss) => ss.id === session.section_subject_id)
        ?.subject_id ?? ""
    );
  }),
);

$effect(() => {
  if (
    session?.section_subject_id &&
    !selectedSectionId &&
    allSectionSubjects.length > 0
  ) {
    const matched = allSectionSubjects.find(
      (ss) => ss.id === session.section_subject_id,
    );
    if (matched) {
      selectedSectionId = matched.section_id;
      selectedSubjectId = matched.subject_id;
    }
  }
});

const sectionSubjectsForSelectedSection = $derived(
  selectedSectionId
    ? allSectionSubjects.filter(
        (ss) => ss.section_id === selectedSectionId && ss.is_active,
      )
    : [],
);

const filteredSubjects = $derived.by(() => {
  if (!selectedSectionId) return allSubjects;
  const ids = new Set(
    sectionSubjectsForSelectedSection.map((ss) => ss.subject_id),
  );
  return allSubjects.filter((s) => ids.has(s.id));
});

function syncSectionSubject(sectionId: string, subjectId: string) {
  if (!sectionId || !subjectId) {
    form.values.section_subject_id = "";
    return;
  }
  const match = allSectionSubjects.find(
    (ss) =>
      ss.section_id === sectionId &&
      ss.subject_id === subjectId &&
      ss.is_active,
  );
  form.values.section_subject_id = match?.id ?? "";
}

const form = new FormController<
  LiveSessionDraft,
  z.infer<typeof liveSessionSchema>
>({
  initialValues: untrack(() => ({
    title: session?.title ?? "",
    title_ar: session?.title_ar ?? "",
    provider:
      (session?.provider as LiveProvider) ?? ("livekit" as LiveProvider),
    external_join_url: session?.external_join_url ?? "",
    section_subject_id: session?.section_subject_id ?? "",
    student_media_mode: parseStudentMediaMode(session?.settings_json),
    scheduled_start_at: toDatetimeLocalValue(session?.scheduled_start_at),
  })),
  schema: liveSessionSchema,
});

function fieldError(field: string): string | undefined {
  return form.errors[field]?.[0];
}

function providerLabel(provider: LiveProvider): string {
  switch (provider) {
    case "livekit":
      return m.live_provider_livekit();
    case "external_zoom":
      return m.live_provider_zoom();
    case "external_meet":
      return m.live_provider_meet();
    case "external_jitsi":
      return m.live_provider_jitsi();
    case "external_url":
      return m.live_provider_url();
  }
}

function studentMediaModeLabel(mode: StudentMediaMode): string {
  switch (mode) {
    case "audio_only":
      return m.live_student_media_audio_only();
    case "audio_video":
      return m.live_student_media_audio_video();
    default:
      return m.live_student_media_listen_only();
  }
}

async function handleSubmit(e: SubmitEvent) {
  e.preventDefault();
  const submitted = await form.submit(async (draft) => {
    try {
      const en = draft.title?.trim() ?? "";
      const ar = draft.title_ar?.trim() ?? "";
      const externalUrl =
        draft.provider === "livekit"
          ? null
          : draft.external_join_url?.trim() || null;
      const sectionSubjectId = draft.section_subject_id?.trim() || null;
      const scheduledStartAt = draft.scheduled_start_at?.trim()
        ? new Date(draft.scheduled_start_at).toISOString()
        : null;
      const settingsJson = JSON.stringify({
        student_media_mode: draft.student_media_mode,
      });

      if (session?.id) {
        await api.updateLiveSession(session.id, {
          title: en || ar,
          title_ar: ar || en || null,
          provider: draft.provider,
          external_join_url: externalUrl,
          section_subject_id: sectionSubjectId,
          scheduled_start_at: scheduledStartAt,
          settings_json: settingsJson,
        });
      } else {
        await api.createLiveSession({
          title: en || ar,
          title_ar: ar || en || null,
          provider: draft.provider,
          external_join_url: externalUrl,
          section_subject_id: sectionSubjectId,
          scheduled_start_at: scheduledStartAt,
          settings_json: settingsJson,
        });
      }
    } catch (err) {
      toast.error(err instanceof Error ? err.message : m.live_create_failed());
      throw err;
    }
  });
  if (submitted) {
    toast.success(m.live_created_toast());
    form.reset();
    onSuccess();
  } else if (form.formError) {
    toast.error(form.formError);
  }
}
</script>

<form onsubmit={handleSubmit} class="flex flex-col h-full overflow-hidden gap-0">
  <SheetHeader class="text-start select-none px-6 py-4 border-b border-border/40 shrink-0">
    <SheetTitle class="text-xl font-bold text-foreground">
      {isEdit ? m.common_action_edit_simple() : m.live_new_session()}
    </SheetTitle>
  </SheetHeader>

  <div class="flex-1 overflow-y-auto p-6 flex flex-col gap-5 scrollbar-hide">
    <BilingualNameFields
      arId="live_title_ar"
      enId="live_title_en"
      arLabel={m.live_title_ar_label()}
      enLabel={m.live_title_label()}
      bind:arValue={form.values.title_ar}
      bind:enValue={form.values.title}
      arError={fieldError("title_ar")}
      enError={fieldError("title")}
      onArBlur={() => form.markTouched("title_ar")}
      onEnBlur={() => form.markTouched("title")}
      kind="label"
      requestSuggestion={suggestLocalTranslation}
      arRequired
      disabled={form.isSubmitting}
      loadingMessage={m.bilingual_entry_loading()}
      failureMessage=""
    />

    <FormField
      label={m.live_provider_label()}
      id="live_provider"
      error={fieldError("provider")}
    >
      {#snippet children()}
        <Select
          type="single"
          value={form.values.provider}
          onValueChange={(value) => {
            form.values.provider = value as LiveProvider;
          }}
        >
          <SelectTrigger class="w-full">
            <span>{providerLabel(form.values.provider)}</span>
          </SelectTrigger>
          <SelectContent>
            <SelectItem value="livekit">{m.live_provider_livekit()}</SelectItem>
            <SelectItem value="external_zoom">{m.live_provider_zoom()}</SelectItem>
            <SelectItem value="external_meet">{m.live_provider_meet()}</SelectItem>
            <SelectItem value="external_jitsi">{m.live_provider_jitsi()}</SelectItem>
            <SelectItem value="external_url">{m.live_provider_url()}</SelectItem>
          </SelectContent>
        </Select>
      {/snippet}
    </FormField>

    {#if form.values.provider !== "livekit"}
      <FormField
        label={m.live_provider_url()}
        id="live_external_join_url"
        error={fieldError("external_join_url")}
        required
      >
        {#snippet children()}
          <Input
            id="live_external_join_url"
            type="url"
            bind:value={form.values.external_join_url}
            placeholder={m.live_external_url_placeholder()}
          />
        {/snippet}
      </FormField>
    {/if}

    <FormField
      label={m.live_section_subject_label()}
      id="live_section_id"
    >
      {#snippet children()}
        <SectionSelect
          id="live_section_id"
          {orgId}
          value={selectedSectionId || null}
          showAllOption
          allOptionLabel={m.live_section_subject_all()}
          placeholder={m.live_section_subject_all()}
          onchange={(val) => {
            const nextSectionId = val ?? "";
            selectedSectionId = nextSectionId;
            selectedSubjectId = "";
            syncSectionSubject(nextSectionId, "");
          }}
        />
      {/snippet}
    </FormField>

    {#if selectedSectionId}
      <FormField
        label={m.learning_subject_label()}
        id="live_subject_id"
      >
        {#snippet children()}
          <SubjectSelect
            id="live_subject_id"
            {orgId}
            items={filteredSubjects}
            value={selectedSubjectId || null}
            onchange={(val) => {
              const nextSubjectId = val ?? "";
              selectedSubjectId = nextSubjectId;
              syncSectionSubject(selectedSectionId, nextSubjectId);
            }}
          />
        {/snippet}
      </FormField>
    {/if}

    {#if form.values.provider === "livekit"}
      <FormField
        label={m.live_student_media_label()}
        id="live_student_media_mode"
      >
        {#snippet children()}
          <Select
            type="single"
            value={form.values.student_media_mode}
            onValueChange={(value) => {
              form.values.student_media_mode = value as StudentMediaMode;
            }}
          >
            <SelectTrigger class="w-full">
              <span>{studentMediaModeLabel(form.values.student_media_mode)}</span>
            </SelectTrigger>
            <SelectContent>
              <SelectItem value="listen_only">
                {m.live_student_media_listen_only()}
              </SelectItem>
              <SelectItem value="audio_only">
                {m.live_student_media_audio_only()}
              </SelectItem>
              <SelectItem value="audio_video">
                {m.live_student_media_audio_video()}
              </SelectItem>
            </SelectContent>
          </Select>
        {/snippet}
      </FormField>
    {/if}

    <FormField
      label={m.live_scheduled_start_label()}
      id="live_scheduled_start_at"
    >
      {#snippet children()}
        <Input
          id="live_scheduled_start_at"
          type="datetime-local"
          bind:value={form.values.scheduled_start_at}
        />
      {/snippet}
    </FormField>
  </div>

  <div class="px-6 py-3 border-t border-border/40 flex gap-2 justify-end shrink-0 bg-background/50">
    <Button
      type="button"
      variant="ghost"
      onclick={onCancel}
      disabled={form.isSubmitting}
    >
      {m.common_action_cancel()}
    </Button>
    <Button
      type="submit"
      variant="lime"
      class="font-semibold"
      disabled={form.isSubmitting}
    >
      {form.isSubmitting ? m.common_state_saving() : m.common_action_save()}
    </Button>
  </div>
</form>
